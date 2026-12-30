use aries_apis::Model;
use aries_settings::Effort;
use gpui_kit::component::IndexPath;
use gpui_kit::component::input::InputState;
use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::*;

struct ModelSuggestion {
    id: SharedString,
    search_key: String,
    context_window: Option<u64>,
    effort: Option<Effort>,
}

impl ModelSuggestion {
    fn new(model: Model) -> Self {
        let search_key = model.id.to_lowercase();
        let context_window = model.context_window();
        let effort =
            model.effort.map(|effort| Effort::new(effort.supported_levels, effort.default_level));
        Self { id: model.id.into(), search_key, context_window, effort }
    }
}

pub struct ModelSuggestions {
    models: Vec<ModelSuggestion>,
    filtered: Vec<SharedString>,
    browse_query: Option<String>,
    selected: Option<IndexPath>,
    input: Entity<InputState>,
}

impl ModelSuggestions {
    pub fn new(models: Vec<Model>, input: Entity<InputState>) -> Self {
        let models = models.into_iter().map(ModelSuggestion::new).collect();
        Self { models, filtered: Vec::new(), browse_query: None, selected: None, input }
    }

    pub fn model_metadata(&self, id: &str) -> Option<(Option<u64>, Option<&Effort>)> {
        let model = self.models.iter().find(|model| model.id.as_ref() == id)?;
        Some((model.context_window, model.effort.as_ref()))
    }

    pub fn show_all(&mut self, query: String) {
        self.browse_query = Some(query);
        self.filtered = self.models.iter().map(|model| model.id.clone()).collect();
    }
}

impl ListDelegate for ModelSuggestions {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        query: &str,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        if self.browse_query.take().as_deref() == Some(query) {
            return Task::ready(());
        }
        let search_key = query.to_lowercase();
        self.filtered.clear();
        for model in &self.models {
            if model.search_key.contains(&search_key) {
                self.filtered.push(model.id.clone());
            }
        }
        Task::ready(())
    }

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.filtered.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let name = self.filtered.get(ix.row)?;
        Some(ListItem::new(name.clone()).child(name.clone()))
    }

    fn item_accessibility_label(&self, ix: IndexPath, _: &App) -> Option<SharedString> {
        self.filtered.get(ix.row).cloned()
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        if let Some(name) = self.selected.and_then(|ix| self.filtered.get(ix.row)) {
            self.input.update(cx, |input, cx| input.replace_all(name.clone(), window, cx));
        }
    }
}
