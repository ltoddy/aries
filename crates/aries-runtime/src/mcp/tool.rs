use std::collections::HashMap;
use std::sync::Arc;

use rig::message::ToolName;
use rig::tool::server::{ManagedToolSink, ManagedToolToken, ToolServerHandle};
use rig::tool::{DynamicTool, ToolContext};

pub struct NamespacedToolSink {
    server_name: String,
    tools: ToolServerHandle,
}

impl NamespacedToolSink {
    pub fn new(server_name: impl Into<String>, tools: ToolServerHandle) -> Self {
        let server_name = server_name.into();

        Self { server_name, tools }
    }

    fn namespace(&self, tool: DynamicTool) -> DynamicTool {
        let alias = format!("mcp__{}__{}", self.server_name, tool.name());
        let name = ToolName::new(alias).expect("MCP tool aliases always have a nonempty prefix");
        let definition = tool.definition();
        let tool = Arc::new(tool);
        let live_tool = Arc::clone(&tool);

        DynamicTool::new_with_context(
            name,
            definition.description,
            definition.parameters,
            move |context: &mut ToolContext, args| {
                let tool = Arc::clone(&tool);
                Box::pin(async move { tool.run_with(context, args).await })
            },
        )
        .with_annotations(definition.annotations)
        .with_liveness(move || live_tool.is_live())
    }
}

impl ManagedToolSink for NamespacedToolSink {
    fn add_managed_tools(&self, tools: Vec<DynamicTool>) -> HashMap<String, ManagedToolToken> {
        self.tools.add_managed_tools(tools.into_iter().map(|tool| self.namespace(tool)).collect())
    }

    fn reconcile_managed_tools(
        &self,
        expected: HashMap<String, ManagedToolToken>,
        tools: Vec<DynamicTool>,
    ) -> HashMap<String, ManagedToolToken> {
        self.tools.reconcile_managed_tools(
            expected,
            tools.into_iter().map(|tool| self.namespace(tool)).collect(),
        )
    }
}
