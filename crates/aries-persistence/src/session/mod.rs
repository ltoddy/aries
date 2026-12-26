#[cfg(test)]
mod tests;

use jiff::Timestamp;
use toasty::Db;
use toasty::codegen_support::{FieldExprTarget, List};
use toasty::stmt::{Assign, IntoExpr};

#[derive(Clone, Debug, toasty::Model)]
#[table = "sessions"]
pub struct Session {
    #[key]
    #[auto(increment)]
    id: u64,

    #[index]
    pub session_id: String,

    title: Option<String>,
    pub archived: bool,

    #[index]
    pub cwd: String,
    pub root_dir: String,
    pub transcript_path: String,

    #[index]
    #[auto]
    pub created_at: Timestamp,

    pub updated_at: Timestamp,
}

impl Session {
    const UNTITLED_SESSION: &str = "Untitled Session";

    pub fn title(&self) -> String {
        self.title.clone().unwrap_or_else(|| Self::UNTITLED_SESSION.to_owned())
    }

    pub fn has_title(&self) -> bool {
        self.title.is_some()
    }
}

#[derive(Clone)]
pub struct SessionRepository {
    db: Db,
}

impl SessionRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    pub async fn create(
        &mut self,
        session_id: impl IntoExpr<String>,
        cwd: impl IntoExpr<String>,
        root_dir: impl IntoExpr<String>,
        transcript_path: impl IntoExpr<String>,
    ) -> toasty::Result<Session> {
        Session::create()
            .session_id(session_id)
            .archived(false)
            .cwd(cwd)
            .root_dir(root_dir)
            .transcript_path(transcript_path)
            .created_at(Timestamp::now())
            .updated_at(Timestamp::now())
            .exec(&mut self.db)
            .await
    }

    pub async fn find_by_cwd(
        &mut self,
        cwd: impl IntoExpr<String>,
    ) -> toasty::Result<Vec<Session>> {
        Session::filter(Session::fields().cwd().eq(cwd))
            .order_by(Session::fields().created_at().desc())
            .exec(&mut self.db)
            .await
    }

    pub async fn find(&mut self) -> toasty::Result<Vec<Session>> {
        Session::all().order_by(Session::fields().updated_at().desc()).exec(&mut self.db).await
    }

    pub async fn find_last_by_session_id(
        &mut self,
        session_id: impl IntoExpr<String>,
    ) -> toasty::Result<Option<Session>> {
        Session::filter(Session::fields().session_id().eq(session_id))
            .order_by((Session::fields().created_at().desc(), Session::fields().id().desc()))
            .first()
            .exec(&mut self.db)
            .await
    }

    pub async fn find_by_session_id_in(
        &mut self,
        session_ids: impl IntoExpr<List<String>>,
    ) -> toasty::Result<Vec<Session>> {
        Session::filter(Session::fields().session_id().in_list(session_ids))
            .exec(&mut self.db)
            .await
    }

    pub async fn find_by_updated_at_less_than(
        &mut self,
        updated_at: Timestamp,
    ) -> toasty::Result<Vec<Session>> {
        Session::filter(Session::fields().updated_at().lt(updated_at)).exec(&mut self.db).await
    }

    pub async fn find_by_title(
        &mut self,
        title: impl IntoExpr<Option<String>>,
    ) -> toasty::Result<Vec<Session>> {
        let title = title.into_expr();
        let filter = Session::fields()
            .title()
            .is_none()
            .and(title.clone().is_none())
            .or(Session::fields().title().eq(title));

        Session::filter(filter).exec(&mut self.db).await
    }

    pub async fn update_title_by_session_id(
        &mut self,
        session_id: impl IntoExpr<String>,
        title: impl Assign<FieldExprTarget<Option<String>>>,
    ) -> toasty::Result<()> {
        Session::update_by_session_id(session_id)
            .title(title)
            .updated_at(Timestamp::now())
            .exec(&mut self.db)
            .await
    }

    pub async fn update_archived_by_session_id(
        &mut self,
        session_id: impl IntoExpr<String>,
        archived: bool,
    ) -> toasty::Result<()> {
        Session::update_by_session_id(session_id)
            .archived(archived)
            .updated_at(Timestamp::now())
            .exec(&mut self.db)
            .await
    }

    pub async fn delete_by_session_id(
        &mut self,
        session_id: impl IntoExpr<String>,
    ) -> toasty::Result<()> {
        Session::delete_by_session_id(&mut self.db, session_id).await
    }

    pub async fn delete_by_session_id_in(
        &mut self,
        session_ids: impl IntoExpr<List<String>>,
    ) -> toasty::Result<()> {
        Session::filter(Session::fields().session_id().in_list(session_ids))
            .delete()
            .exec(&mut self.db)
            .await
    }
}
