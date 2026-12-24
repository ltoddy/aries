use std::path::PathBuf;

use agent_client_protocol::AcpAgentConfig;
use aries_init::GlobalContext;
use aries_settings::{SettingError, SettingLoader};
use gpui_kit::assets::AllAssets;
use gpui_kit::base::Root;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, TitleBar};
use gpui_kit::*;
use thiserror::Error;
use tokio::runtime::Handle;

use crate::i18n::app as text;
use crate::ipc::Ipc;
use crate::setup::Setup;
use crate::workspace::settings::{LoadedPreferences, Preferences, load_shared_setting};
use crate::workspace::{UserAvatar, WorkspaceView};
use crate::{OpenWorkspace, Quit, RestoreWorkspace, error, pet};

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("{}", text::runtime_failed())]
    Runtime { source: std::io::Error },
    #[error("{}", text::directory_failed(path.display()))]
    Access { path: PathBuf, source: std::io::Error },
    #[error("{}", text::settings_unreadable())]
    Settings { source: SettingError },
    #[error("could not locate the Aries Desktop executable")]
    Executable { source: std::io::Error },
    #[error("could not access the Aries ACP executable at {}", path.display())]
    Agent { path: PathBuf, source: std::io::Error },
}

impl StartupError {
    pub fn runtime(source: std::io::Error) -> Self {
        Self::Runtime { source }
    }

    pub fn access(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Access { path: path.into(), source }
    }

    fn settings(source: SettingError) -> Self {
        Self::Settings { source }
    }

    fn executable(source: std::io::Error) -> Self {
        Self::Executable { source }
    }

    fn agent(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Agent { path: path.into(), source }
    }
}

fn acp_agent() -> Result<AcpAgentConfig, StartupError> {
    let desktop = std::env::current_exe().map_err(StartupError::executable)?;
    let agent = desktop.with_file_name(format!("aries{}", std::env::consts::EXE_SUFFIX));
    match std::fs::metadata(&agent) {
        Ok(metadata) if metadata.is_file() => Ok(AcpAgentConfig::new(agent).arg("acp")),
        Ok(_) => Err(StartupError::agent(agent, std::io::Error::other("expected a regular file"))),
        Err(source) => Err(StartupError::agent(agent, source)),
    }
}

pub fn run() -> Result<(), StartupError> {
    let agent = acp_agent()?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(StartupError::runtime)?;
    let context = runtime.block_on(GlobalContext::new());
    let root_dir = context.root_dir();
    crate::panic::install(root_dir.join("logs").join("desktop-panic.log"));
    let preferences = Preferences::load_or_default(root_dir.join(Preferences::FILE_NAME));
    preferences.0.language().activate();
    let directory = context.current_dir();
    let cwd = directory.canonicalize().map_err(|source| StartupError::access(directory, source))?;
    let loader = SettingLoader::new(root_dir);
    let setting = runtime.block_on(load_shared_setting(&loader)).map_err(StartupError::settings)?;
    let runtime_handle = runtime.handle().clone();
    let setup = (!setting.has_models())
        .then(|| Setup::new(loader, runtime_handle.clone(), setting.nickname().to_owned()));
    let app = gpui_kit::application().with_assets(AllAssets);
    app.on_reopen(|cx| cx.dispatch_action(&RestoreWorkspace));
    let avatar = UserAvatar::load(setting.nickname(), root_dir.join(UserAvatar::FILE_NAME));
    app.run(move |cx| {
        gpui_kit::init(cx);
        cx.set_global(avatar);
        launch(cx, cwd, context, runtime_handle, preferences, setup, agent);
    });
    Ok(())
}

pub fn show_error(error: &StartupError) {
    let StartupError::Settings { source } = error else {
        return;
    };
    let (title, path) = match source {
        SettingError::JsonParse { path, .. } => (text::settings_invalid(), path),
        SettingError::Io { path, .. } => (text::settings_unreadable(), path),
        _ => return,
    };
    let notice = SettingsNotice::new(title, path.display().to_string());
    gpui_kit::application().with_assets(AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        crate::keymap::init(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        let window = gpui_kit::open_window(settings_notice_options(cx), cx, |window, cx| {
            window.on_window_should_close(cx, |window, cx| {
                window.defer(cx, |_, cx| cx.quit());
                false
            });
            cx.new(|_| notice)
        });
        cx.spawn(async move |cx| {
            let opened = window.await;
            cx.update(|cx| match opened {
                Ok(_) => cx.activate(true),
                Err(error) => {
                    error::log("无法显示启动错误", error.as_ref());
                    cx.quit();
                },
            });
        })
        .detach();
    });
}

fn settings_notice_options(cx: &mut App) -> WindowOptions {
    let mut options = WindowOptions::default();
    let bounds = Bounds::centered(None, size(px(560.), px(260.)), cx);
    options.window_bounds = Some(WindowBounds::Windowed(bounds));
    options.titlebar = Some(TitlebarOptions::default());
    options
}

struct SettingsNotice {
    title: &'static str,
    path: String,
}

impl SettingsNotice {
    fn new(title: &'static str, path: String) -> Self {
        Self { title, path }
    }
}

impl Render for SettingsNotice {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("startup-settings-error")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(div().text_lg().font_weight(FontWeight::MEDIUM).child(self.title))
            .child(gpui_kit::base::SelectableText::new("startup-settings-path", self.path.clone()))
            .child(text::settings_recovery())
            .child(
                div().flex().justify_end().child(
                    Button::new("quit-after-startup-error")
                        .label(text::quit())
                        .on_click(|_, _, cx| cx.quit()),
                ),
            )
    }
}

fn launch(
    cx: &mut App,
    cwd: impl Into<PathBuf>,
    context: GlobalContext,
    runtime: Handle,
    preferences: LoadedPreferences,
    setup: Option<Setup>,
    agent: AcpAgentConfig,
) {
    #[cfg(target_os = "macos")]
    crate::sensevoice::installation::Installation::init(context.root_dir(), runtime.clone(), cx);
    Ipc::init(runtime.clone(), context.clone(), cx);
    crate::keymap::init(cx);
    #[cfg(target_os = "macos")]
    {
        cx.on_action(|_: &crate::Hide, cx| cx.hide());
        install_menu(cx);
    }
    if let Some(setup) = setup {
        let cwd: PathBuf = cwd.into();
        setup.open(cx, move |window, cx| {
            open_workspace(cx, cwd, context, runtime, preferences, agent, Some(window));
        });
    } else {
        open_workspace(cx, cwd, context, runtime, preferences, agent, None);
    }
}

fn open_workspace(
    cx: &mut App,
    cwd: impl Into<PathBuf>,
    context: GlobalContext,
    runtime: Handle,
    preferences: LoadedPreferences,
    agent: AcpAgentConfig,
    setup_window: Option<AnyWindowHandle>,
) {
    let cwd: PathBuf = cwd.into();
    let position_file = context.root_dir().join("pet-position.json");
    let window = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        cx.new(|cx| WorkspaceView::new(cwd, context, runtime, agent, preferences, window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = window.await;
        cx.update(|cx| match opened {
            Ok((handle, workspace)) => {
                workspace_opened(handle, &workspace, position_file, cx);
                if let Some(setup_window) = setup_window {
                    let _ = setup_window.update(cx, |_, window, _| window.remove_window());
                }
            },
            Err(error) => {
                error::log("无法创建窗口", error.as_ref());
                cx.quit();
            },
        });
    })
    .detach();
}

fn workspace_opened(
    handle: AnyWindowHandle,
    workspace: &Entity<WorkspaceView>,
    position_file: impl Into<PathBuf>,
    cx: &mut App,
) {
    install_quit(handle, workspace, cx);
    configure_window(handle, workspace, cx);
    cx.on_action(|_: &OpenWorkspace, cx| pet::open_workspace(cx));
    cx.on_action(move |_: &RestoreWorkspace, cx| {
        cx.defer(move |cx| {
            cx.activate(true);
            if let Err(error) = handle.update(cx, |_, window, _| pet::show_main(window)) {
                tracing::debug!(%error, "无法恢复主窗口");
            }
        });
    });
    pet::init(workspace, handle, position_file, cx);
    cx.activate(true);
}

#[cfg(target_os = "macos")]
pub fn install_menu(cx: &mut App) {
    use crate::{Hide, OpenSettings, ShowFilesSidebar, ShowGitSidebar, ShowSessionsSidebar};

    cx.set_menus([Menu::new("Aries Desktop").items([
        MenuItem::action(text::show_workspace(), RestoreWorkspace),
        MenuItem::action(text::settings(), OpenSettings),
        MenuItem::action(text::show_sessions(), ShowSessionsSidebar),
        MenuItem::action(text::show_files(), ShowFilesSidebar),
        MenuItem::action(text::show_git(), ShowGitSidebar),
        MenuItem::separator(),
        MenuItem::action(text::hide_app(), Hide),
        MenuItem::separator(),
        MenuItem::action(text::quit_app(), Quit),
    ])]);
}

fn window_options(cx: &mut App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1180.), px(760.)),
            cx,
        ))),
        window_min_size: Some(size(px(760.), px(520.))),
        window_background: if cfg!(target_os = "macos") {
            WindowBackgroundAppearance::Blurred
        } else {
            WindowBackgroundAppearance::Opaque
        },
        titlebar: Some(TitlebarOptions {
            title: Some("Aries Desktop".into()),
            ..TitleBar::title_bar_options()
        }),
        ..TitleBar::window_options()
    }
}

fn install_quit(handle: AnyWindowHandle, workspace: &Entity<WorkspaceView>, cx: &mut App) {
    let workspace = workspace.downgrade();
    cx.on_action(move |_: &Quit, cx| {
        cx.stop_propagation();
        let workspace = workspace.clone();
        cx.defer(move |cx| {
            let Some(workspace) = workspace.upgrade() else {
                cx.quit();
                return;
            };
            if let Err(error) = handle.update(cx, |_, window, cx| {
                pet::show_main(window);
                workspace.update(cx, |workspace, cx| workspace.request_quit(window, cx));
            }) {
                error::log("无法请求退出", error.as_ref());
            }
        });
    });
}

fn configure_window(handle: AnyWindowHandle, workspace: &Entity<WorkspaceView>, cx: &mut App) {
    let workspace = workspace.downgrade();
    if let Err(error) = cx.update_window(handle, |_, window, cx| {
        window.on_window_should_close(cx, move |window, cx| {
            let workspace = workspace.clone();
            window.defer(cx, move |window, cx| {
                #[cfg(target_os = "macos")]
                if pet::is_available(cx) {
                    match pet::hide_main(window) {
                        Ok(()) => return,
                        Err(error) => tracing::debug!(%error, "无法隐藏主窗口"),
                    }
                }
                let _ = workspace.update(cx, |workspace, cx| workspace.request_quit(window, cx));
            });
            false
        });
        Root::update(window, cx, |root, _, cx| {
            root.style().background = Some(cx.theme().background.opacity(0.).into());
            cx.notify();
        });
    }) {
        error::log("无法配置窗口外观", error.as_ref());
    }
}
