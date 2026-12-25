messages! {
    runtime_failed: ("无法启动 Tokio 运行时", "Couldn’t start the Tokio runtime"),
    directory_failed(path): ("无法访问启动目录 {path}", "Couldn’t access the startup folder {path}"),
    settings_unreadable: ("无法读取共享设置", "Couldn’t read shared settings"),
    settings_invalid: ("共享设置格式无效", "Invalid shared settings format"),
    settings_recovery: ("原文件未被修改。请检查文件内容和权限，或从备份恢复，再重新启动 Aries Desktop。", "The file hasn’t been changed. Check its contents and permissions, or restore it from a backup, then restart Aries Desktop."),
    quit: ("退出", "Quit"),
    copy_details: ("复制详情", "Copy details"),
    error_details(title, details): ("{title}：{details}", "{title}: {details}"),
    ipc_endpoint: ("无法连接本地 IPC 服务", "Couldn’t connect to the local IPC service"),
    ipc_socket_path: ("本地 IPC 套接字路径不是有效的 UTF-8", "The local IPC socket path is not valid UTF-8"),
    ipc_startup_timeout: ("本地 IPC 服务启动超时", "The local IPC service timed out during startup"),
    ipc_exit: ("本地 IPC 服务异常退出", "The local IPC service exited unexpectedly"),
    ipc_stopped: ("本地 IPC 服务已停止", "The local IPC service has stopped"),
    ipc_unavailable: ("本地 IPC 服务不可用", "The local IPC service is unavailable"),
    ipc_request_timeout: ("本地 IPC 请求超时", "The local IPC request timed out"),
    ipc_estimate_space: ("无法估算可释放空间", "Couldn’t estimate reclaimable space"),
    ipc_reclaim_space: ("无法通过本地 IPC 服务清理空间", "Couldn’t reclaim space using the local IPC service"),
    ipc_usage: ("无法查询本地 IPC 服务的用量数据", "Couldn’t retrieve usage from the local IPC service"),
    ipc_today_usage: ("无法查询本地 IPC 服务的当日用量数据", "Couldn’t retrieve today’s usage from the local IPC service"),
    ipc_subagents: ("无法查询本地 IPC 服务的子 Agent 列表", "Couldn’t retrieve the session’s subagents from the local IPC service"),
    ipc_system_prompt: ("无法查询本地 IPC 服务的会话系统提示词", "Couldn’t retrieve the session’s system prompt from the local IPC service"),
}

#[cfg(target_os = "macos")]
messages! {
    show_workspace: ("显示工作区", "Show Workspace"),
    settings: ("设置…", "Settings…"),
    show_sessions: ("显示会话列表", "Show Sessions"),
    show_files: ("显示文件树", "Show File Tree"),
    show_git: ("显示 Git 变更", "Show Git Changes"),
    hide_app: ("隐藏 Aries Desktop", "Hide Aries Desktop"),
    quit_app: ("退出 Aries Desktop", "Quit Aries Desktop"),
}
