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

use crate::ipc::Ipc;
use crate::setup::Setup;
use crate::workspace::settings::load_shared_setting;
use crate::workspace::{UserAvatar, WorkspaceView};
use crate::{OpenWorkspace, Quit, RestoreWorkspace, error, pet};

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("无法启动 Tokio 运行时")]
    Runtime { source: std::io::Error },
    #[error("无法访问启动目录 {}", path.display())]
    Access { path: PathBuf, source: std::io::Error },
    #[error("无法读取共享设置")]
    Settings { source: SettingError },
}

impl StartupError {
    pub fn runtime(source: std::io::Error) -> Self {
        Self::Runtime { source }
    }

    pub fn access(path: PathBuf, source: std::io::Error) -> Self {
        Self::Access { path, source }
    }

    fn settings(source: SettingError) -> Self {
        Self::Settings { source }
    }
}

pub fn run() -> Result<(), StartupError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(StartupError::runtime)?;
    let context = runtime.block_on(GlobalContext::new());
    let root_dir = context.root_dir();
    crate::panic::install(root_dir.join("logs").join("desktop-panic.log"));
    let directory = context.current_dir().to_path_buf();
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
        launch(cx, cwd, context, runtime_handle, setup);
    });
    Ok(())
}

pub fn show_error(error: &StartupError) {
    let StartupError::Settings { source } = error else {
        return;
    };
    let (title, path) = match source {
        SettingError::JsonParse { path, .. } => ("共享设置格式无效", path),
        SettingError::Io { path, .. } => ("无法读取共享设置", path),
        _ => return,
    };
    let notice = SettingsNotice::new(title, path.display().to_string());
    gpui_kit::application().with_assets(AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        crate::keymap::init(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        match gpui_kit::open_window(settings_notice_options(cx), cx, |window, cx| {
            window.on_window_should_close(cx, |window, cx| {
                window.defer(cx, |_, cx| cx.quit());
                false
            });
            cx.new(|_| notice)
        }) {
            Ok(_) => cx.activate(true),
            Err(error) => {
                error::log("无法显示启动错误", error.as_ref());
                cx.quit();
            },
        }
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
            .child("原文件未被修改。请检查文件内容和权限，或从备份恢复，再重新启动 Aries Desktop。")
            .child(
                div().flex().justify_end().child(
                    Button::new("quit-after-startup-error")
                        .label("退出")
                        .on_click(|_, _, cx| cx.quit()),
                ),
            )
    }
}

fn launch(
    cx: &mut App,
    cwd: PathBuf,
    context: GlobalContext,
    runtime: Handle,
    setup: Option<Setup>,
) {
    #[cfg(target_os = "macos")]
    crate::sensevoice::installation::Installation::init(context.root_dir(), &runtime, cx);
    Ipc::init(&runtime, &context, cx);
    crate::keymap::init(cx);
    #[cfg(target_os = "macos")]
    install_menu(cx);
    if let Some(setup) = setup {
        setup.open(cx, move |cx| open_workspace(cx, cwd, context, runtime));
    } else {
        open_workspace(cx, cwd, context, runtime);
    }
}

fn open_workspace(cx: &mut App, cwd: PathBuf, context: GlobalContext, runtime: Handle) {
    let agent =
        AcpAgentConfig::new(context.home_dir().join(".cargo").join("bin").join("aries")).arg("acp");
    let position_file = context.root_dir().join("pet-position.json");
    let window = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        cx.new(|cx| WorkspaceView::new(cwd, context, runtime, agent, window, cx))
    });
    let (handle, workspace) = match window {
        Ok(opened) => opened,
        Err(error) => {
            error::log("无法创建窗口", error.as_ref());
            cx.quit();
            return;
        },
    };
    install_quit(handle, &workspace, cx);
    configure_window(handle, &workspace, cx);
    cx.on_action(|_: &OpenWorkspace, cx| pet::open_workspace(cx));
    cx.on_action(move |_: &RestoreWorkspace, cx| {
        cx.defer(move |cx| {
            cx.activate(true);
            if let Err(error) = handle.update(cx, |_, window, _| pet::show_main(window)) {
                tracing::debug!(%error, "无法恢复主窗口");
            }
        });
    });
    pet::init(&workspace, handle, position_file, cx);
    cx.activate(true);
}

#[cfg(target_os = "macos")]
fn install_menu(cx: &mut App) {
    use crate::{Hide, OpenSettings, ShowFilesSidebar, ShowGitSidebar, ShowSessionsSidebar};

    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.set_menus([Menu::new("Aries Desktop").items([
        MenuItem::action("显示工作区", RestoreWorkspace),
        MenuItem::action("设置…", OpenSettings),
        MenuItem::action("显示会话列表", ShowSessionsSidebar),
        MenuItem::action("显示文件树", ShowFilesSidebar),
        MenuItem::action("显示 Git 变更", ShowGitSidebar),
        MenuItem::separator(),
        MenuItem::action("隐藏 Aries Desktop", Hide),
        MenuItem::separator(),
        MenuItem::action("退出 Aries Desktop", Quit),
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
