use std::future::Future;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::Duration;

use aries_init::GlobalContext;
use aries_ipc::{ConnectError, Connector, ServeError};
use aries_proto::aries_service_client::AriesServiceClient;
use aries_proto::{
    GetSessionSystemPromptRequest, GetSessionSystemPromptResponse, GetTodayTokenUsageRequest,
    GetTodayTokenUsageResponse, ListSessionSubagentsRequest, ListTokenUsagesRequest,
    ListTokenUsagesResponse, ReclaimSpaceRequest, Subagent,
};
use gpui_kit::{App, Global, Subscription};
use thiserror::Error;
use tokio::runtime::Handle;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time;
use tonic::transport::Channel;
use tonic::{Code, Request, Response, Status};

use crate::error;
use crate::i18n::app as text;

const CONNECT_RETRY_DELAY: Duration = Duration::from_millis(50);
const CONNECT_ATTEMPT_TIMEOUT: Duration = Duration::from_millis(500);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(3);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const RECLAIM_TIMEOUT: Duration = Duration::from_secs(120);
const SHUTDOWN_GRACE: Duration = Duration::from_millis(100);
const SHUTDOWN_ABORT_WAIT: Duration = Duration::from_millis(50);

type Service = AriesServiceClient<Channel>;

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("{}", text::ipc_endpoint())]
    Endpoint { source: tonic::transport::Error },
    #[error("{}", text::ipc_socket_path())]
    SocketPath,
    #[error("{}", text::ipc_startup_timeout())]
    StartupTimeout,
    #[error("{}", text::ipc_exit())]
    Server { source: ServeError },
    #[error("{}", text::ipc_stopped())]
    Stopped,
    #[error("{}", text::ipc_unavailable())]
    Unavailable { source: Arc<Self> },
    #[error("{}", text::ipc_request_timeout())]
    RequestTimeout,
    #[error("{}", text::ipc_usage())]
    ListTokenUsages { source: tonic::Status },
    #[error("{}", text::ipc_today_usage())]
    GetTodayTokenUsage { source: tonic::Status },
    #[error("{}", text::ipc_subagents())]
    ListSessionSubagents { source: tonic::Status },
    #[error("{}", text::ipc_system_prompt())]
    GetSessionSystemPrompt { source: tonic::Status },
    #[error("{}", text::ipc_estimate_space())]
    EstimateSpace { source: tonic::Status },
    #[error("{}", text::ipc_reclaim_space())]
    ReclaimSpace { source: tonic::Status },
}

impl IpcError {
    fn endpoint(source: tonic::transport::Error) -> Self {
        Self::Endpoint { source }
    }

    fn socket_path() -> Self {
        Self::SocketPath
    }

    fn startup_timeout(_: time::error::Elapsed) -> Self {
        Self::StartupTimeout
    }

    fn server(source: ServeError) -> Self {
        Self::Server { source }
    }

    fn stopped() -> Self {
        Self::Stopped
    }

    fn unavailable(source: Arc<Self>) -> Self {
        Self::Unavailable { source }
    }

    fn request_timeout(_: time::error::Elapsed) -> Self {
        Self::RequestTimeout
    }

    fn list_token_usages(source: tonic::Status) -> Self {
        Self::ListTokenUsages { source }
    }

    fn get_today_token_usage(source: tonic::Status) -> Self {
        Self::GetTodayTokenUsage { source }
    }

    fn estimate_space(source: tonic::Status) -> Self {
        Self::EstimateSpace { source }
    }

    fn reclaim_space(source: tonic::Status) -> Self {
        Self::ReclaimSpace { source }
    }

    fn list_session_subagents(source: tonic::Status) -> Self {
        Self::ListSessionSubagents { source }
    }

    fn get_session_system_prompt(source: tonic::Status) -> Self {
        Self::GetSessionSystemPrompt { source }
    }
}

#[derive(Debug)]
enum Readiness {
    Starting,
    Owned(Service),
    External(Service),
    Unavailable(Arc<IpcError>),
}

impl Readiness {
    fn starting() -> Self {
        Self::Starting
    }

    fn owned(service: Service) -> Self {
        Self::Owned(service)
    }

    fn external(service: Service) -> Self {
        Self::External(service)
    }

    fn unavailable(error: IpcError) -> Self {
        Self::Unavailable(Arc::new(error))
    }
}

#[derive(Clone, Debug)]
pub struct Client {
    runtime: Handle,
    readiness: watch::Receiver<Readiness>,
}

impl Client {
    fn new(runtime: Handle, readiness: watch::Receiver<Readiness>) -> Self {
        Self { runtime, readiness }
    }

    pub fn list_token_usages(&self) -> Result<ListTokenUsagesResponse, IpcError> {
        self.request(
            ListTokenUsagesRequest::default(),
            REQUEST_TIMEOUT,
            IpcError::list_token_usages,
            |mut service, request| async move { service.list_token_usages(request).await },
        )
    }

    pub fn get_today_token_usage(&self) -> Result<GetTodayTokenUsageResponse, IpcError> {
        self.request(
            GetTodayTokenUsageRequest::default(),
            REQUEST_TIMEOUT,
            IpcError::get_today_token_usage,
            |mut service, request| async move { service.get_today_token_usage(request).await },
        )
    }

    pub fn list_session_subagents(&self, session_id: String) -> Result<Vec<Subagent>, IpcError> {
        self.request(
            session_subagents_request(session_id),
            REQUEST_TIMEOUT,
            IpcError::list_session_subagents,
            |mut service, request| async move { service.list_session_subagents(request).await },
        )
        .map(|response| response.subagents)
    }

    pub fn get_session_system_prompt(
        &self,
        session_id: String,
    ) -> Result<GetSessionSystemPromptResponse, IpcError> {
        let request = system_prompt_request(session_id);
        self.request(
            request,
            REQUEST_TIMEOUT,
            IpcError::get_session_system_prompt,
            |mut service, request| async move { service.get_session_system_prompt(request).await },
        )
    }

    pub fn reclaimable_space(&self) -> Result<u64, IpcError> {
        self.request_reclaim_space(reclaim_space_request(true), IpcError::estimate_space)
    }

    pub fn reclaim_space(&self) -> Result<u64, IpcError> {
        self.request_reclaim_space(reclaim_space_request(false), IpcError::reclaim_space)
    }

    fn request_reclaim_space(
        &self,
        request: ReclaimSpaceRequest,
        status_error: fn(Status) -> IpcError,
    ) -> Result<u64, IpcError> {
        self.request(request, RECLAIM_TIMEOUT, status_error, |mut service, request| async move {
            service.reclaim_space(request).await
        })
        .map(|response| response.bytes)
    }

    fn request<M, T, F>(
        &self,
        message: M,
        timeout: Duration,
        status_error: fn(tonic::Status) -> IpcError,
        call: impl FnOnce(Service, Request<M>) -> F,
    ) -> Result<T, IpcError>
    where
        F: Future<Output = Result<tonic::Response<T>, tonic::Status>>,
    {
        self.runtime.block_on(async {
            let service = wait_for_service(self.readiness.clone(), STARTUP_TIMEOUT).await?;
            let mut request = Request::new(message);
            request.set_timeout(timeout);
            bounded_request(timeout, call(service, request), status_error).await
        })
    }
}

fn reclaim_space_request(dry_run: bool) -> ReclaimSpaceRequest {
    ReclaimSpaceRequest { dry_run }
}

fn session_subagents_request(session_id: String) -> ListSessionSubagentsRequest {
    ListSessionSubagentsRequest { session_id }
}

fn system_prompt_request(session_id: String) -> GetSessionSystemPromptRequest {
    GetSessionSystemPromptRequest { session_id }
}

async fn bounded_request<T>(
    timeout: Duration,
    request: impl Future<Output = Result<Response<T>, Status>>,
    status_error: fn(Status) -> IpcError,
) -> Result<T, IpcError> {
    time::timeout(timeout, request)
        .await
        .map_err(IpcError::request_timeout)?
        .map(Response::into_inner)
        .map_err(status_error)
}

async fn wait_for_service(
    mut readiness: watch::Receiver<Readiness>,
    timeout: Duration,
) -> Result<Service, IpcError> {
    let ready =
        time::timeout(timeout, readiness.wait_for(|state| !matches!(state, Readiness::Starting)))
            .await
            .map_err(IpcError::startup_timeout)?
            .map_err(|_| IpcError::stopped())?;
    match &*ready {
        Readiness::Owned(service) | Readiness::External(service) => Ok(service.clone()),
        Readiness::Unavailable(source) => Err(IpcError::unavailable(source.clone())),
        Readiness::Starting => Err(IpcError::stopped()),
    }
}

#[derive(Debug)]
struct ServerTask {
    task: JoinHandle<()>,
    shutdown: Option<oneshot::Sender<()>>,
}

impl ServerTask {
    fn spawn<F>(runtime: &Handle, run: impl FnOnce(oneshot::Receiver<()>) -> F) -> Self
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let (shutdown, requested) = oneshot::channel();
        Self { task: runtime.spawn(run(requested)), shutdown: Some(shutdown) }
    }

    async fn shutdown(mut self, grace: Duration) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if time::timeout(grace, &mut self.task).await.is_err() {
            tracing::debug!("本地 IPC 服务关闭超时，正在取消任务");
            self.task.abort();
            let _ = time::timeout(SHUTDOWN_ABORT_WAIT, &mut self.task).await;
        }
    }
}

impl Drop for ServerTask {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub struct Ipc {
    client: Client,
    _shutdown: Subscription,
}

impl Global for Ipc {}

impl Ipc {
    fn new(client: Client, shutdown: Subscription) -> Self {
        Self { client, _shutdown: shutdown }
    }

    pub fn init(runtime: Handle, context: GlobalContext, cx: &mut App) {
        let (state, readiness) = watch::channel(Readiness::starting());
        let mut server =
            Some(ServerTask::spawn(&runtime, |shutdown| start(context, state, shutdown)));
        let runtime_for_shutdown = runtime.clone();
        let shutdown = cx.on_app_quit(move |_| {
            let task = server
                .take()
                .map(|server| runtime_for_shutdown.spawn(server.shutdown(SHUTDOWN_GRACE)));
            async move {
                if let Some(task) = task {
                    let _ = task.await;
                }
            }
        });
        cx.set_global(Self::new(Client::new(runtime, readiness), shutdown));
    }

    pub fn client(&self) -> Client {
        self.client.clone()
    }
}

async fn start(
    context: GlobalContext,
    state: watch::Sender<Readiness>,
    shutdown: oneshot::Receiver<()>,
) {
    let connector = match Connector::prepare(context.root_dir(), CONNECT_ATTEMPT_TIMEOUT) {
        Ok(connector) => connector,
        Err(ConnectError::SocketPath) => {
            unavailable(&state, IpcError::socket_path());
            return;
        },
        Err(ConnectError::Endpoint(source)) => {
            unavailable(&state, IpcError::endpoint(source));
            return;
        },
    };
    supervise(
        aries_ipc::serve(context, async move {
            let _ = shutdown.await;
        }),
        connect(&connector),
        state,
        STARTUP_TIMEOUT,
    )
    .await;
}

async fn supervise(
    server: impl Future<Output = Result<(), ServeError>>,
    connect: impl Future<Output = Service>,
    state: watch::Sender<Readiness>,
    timeout: Duration,
) {
    let connect = time::timeout(timeout, connect);
    tokio::pin!(server, connect);
    tokio::select! {
        biased;
        result = &mut server => {
            match result {
                Err(ServeError::Bind(source)) if source.kind() == ErrorKind::AddrInUse => {
                    match connect.await {
                        Ok(service) => {
                            tracing::debug!("已连接现有本地 IPC 服务");
                            state.send_replace(Readiness::external(service));
                        },
                        Err(error) => unavailable(&state, IpcError::startup_timeout(error)),
                    }
                },
                result => unavailable(&state, server_exit(result)),
            }
        },
        result = &mut connect => {
            match result {
                Ok(service) => {
                    tracing::debug!("已连接桌面本地 IPC 服务");
                    state.send_replace(Readiness::owned(service));
                    unavailable(&state, server_exit(server.await));
                },
                Err(error) => unavailable(&state, IpcError::startup_timeout(error)),
            }
        },
    }
}

fn server_exit(result: Result<(), ServeError>) -> IpcError {
    match result {
        Ok(()) => IpcError::stopped(),
        Err(source) => IpcError::server(source),
    }
}

fn unavailable(state: &watch::Sender<Readiness>, error: IpcError) {
    tracing::debug!(error = %error::details(&error), "本地 IPC 服务不可用");
    state.send_replace(Readiness::unavailable(error));
}

async fn connect(connector: &Connector) -> Service {
    loop {
        if let Ok(Some(service)) = time::timeout(CONNECT_ATTEMPT_TIMEOUT, async {
            let channel = connector.connect().await.ok()?;
            let mut service = Service::new(channel);
            let result =
                service.get_session_system_prompt(GetSessionSystemPromptRequest::default()).await;
            prompt_probe_answered(result).then_some(service)
        })
        .await
        {
            return service;
        }
        time::sleep(CONNECT_RETRY_DELAY).await;
    }
}

fn prompt_probe_answered(result: Result<Response<GetSessionSystemPromptResponse>, Status>) -> bool {
    match result {
        Ok(_) => true,
        Err(status) => status.code() == Code::NotFound,
    }
}
