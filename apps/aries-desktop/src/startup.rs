use std::io::ErrorKind;
use std::path::PathBuf;

use agent_client_protocol::AcpAgentConfig;
use aries_init::GlobalContext;
use aries_settings::{Setting, SettingError, SettingLoader};
use gpui_kit::assets::AllAssets;
use gpui_kit::base::Root;
use gpui_kit::component::{ActiveTheme, TitleBar};
use gpui_kit::*;
use thiserror::Error;
use tokio::runtime::Handle;

use crate::ipc::{Ipc, IpcError};
use crate::setup::Setup;
use crate::workspace::{UserAvatar, WorkspaceView};
use crate::{OpenWorkspace, Quit, error, pet};

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("无法启动 Tokio 运行时")]
    Runtime { source: std::io::Error },
    #[error("无法访问启动目录 {}", path.display())]
    Access { path: PathBuf, source: std::io::Error },
    #[error("无法启动本地 IPC 服务")]
    Ipc { source: IpcError },
    #[error("无法读取共享模型配置")]
    Settings { source: SettingError },
}

impl StartupError {
    pub fn runtime(source: std::io::Error) -> Self {
        Self::Runtime { source }
    }

    pub fn access(path: PathBuf, source: std::io::Error) -> Self {
        Self::Access { path, source }
    }

    pub fn ipc(source: IpcError) -> Self {
        Self::Ipc { source }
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
    crate::panic::install(context.root_dir().join("logs").join("desktop-panic.log"));
    let directory = context.current_dir().to_path_buf();
    let cwd = directory.canonicalize().map_err(|source| StartupError::access(directory, source))?;
    let loader = SettingLoader::new(context.root_dir());
    let setting = match runtime.block_on(loader.load()) {
        Ok(setting) => setting,
        Err(SettingError::JsonParse { .. }) => Setting::default(),
        Err(SettingError::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {
            Setting::default()
        },
        Err(source) => return Err(StartupError::settings(source)),
    };
    let runtime_handle = runtime.handle().clone();
    let setup = (!setting.has_models())
        .then(|| Setup::new(loader, runtime_handle.clone(), setting.nickname().to_owned()));
    let ipc = Ipc::start(runtime, &context).map_err(StartupError::ipc)?;
    let app = gpui_kit::application().with_assets(AllAssets);
    app.on_reopen(pet::open_workspace);
    let avatar = UserAvatar::load(setting.nickname(), context.root_dir());
    app.run(move |cx| {
        cx.set_global(avatar);
        launch(cx, cwd, ipc, context, runtime_handle, setup);
    });
    Ok(())
}

fn launch(
    cx: &mut App,
    cwd: PathBuf,
    ipc: Ipc,
    context: GlobalContext,
    runtime: Handle,
    setup: Option<Setup>,
) {
    gpui_kit::init(cx);
    ipc.init(cx);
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
    pet::init(&workspace, handle, position_file, cx);
    cx.activate(true);
}

#[cfg(target_os = "macos")]
fn install_menu(cx: &mut App) {
    use crate::{Hide, OpenSettings, ShowFilesSidebar, ShowGitSidebar, ShowSessionsSidebar};

    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.set_menus([Menu::new("Aries Desktop").items([
        MenuItem::action("打开 Aries…", OpenWorkspace),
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
                if let Err(error) = pet::show_main(window) {
                    tracing::debug!(%error, "无法恢复主窗口");
                    return;
                }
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
                    if let Err(error) = pet::hide_main(window) {
                        tracing::debug!(%error, "无法隐藏主窗口");
                    }
                    return;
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
