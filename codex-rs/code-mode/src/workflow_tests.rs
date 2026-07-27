use pretty_assertions::assert_eq;
use serde_json::json;

use super::WorkflowAgentApi;
use super::compile_workflow_source;

fn agent_api() -> WorkflowAgentApi {
    WorkflowAgentApi::V1 {
        spawn_tool: "multi_agent_v1__spawn_agent".to_string(),
        wait_tool: "multi_agent_v1__wait_agent".to_string(),
        close_tool: "multi_agent_v1__close_agent".to_string(),
    }
}

fn v2_agent_api() -> WorkflowAgentApi {
    WorkflowAgentApi::V2 {
        spawn_tool: "spawn_agent".to_string(),
        wait_tool: "wait_agent".to_string(),
        list_tool: "list_agents".to_string(),
        interrupt_tool: "interrupt_agent".to_string(),
    }
}

const SIMPLE_WORKFLOW: &str = r#"
export const meta = {
  name: "simple",
  description: "Return structured input",
};

return { received: args };
"#;

fn workflow_task_namespace(compiled: &str) -> &str {
    let prefix = "const __workflowTaskNamespace = \"";
    let remainder = compiled
        .split_once(prefix)
        .expect("compiled workflow should contain a task namespace")
        .1;
    remainder
        .split_once('"')
        .expect("task namespace should be a string")
        .0
}

#[test]
fn compile_injects_validated_metadata_args_and_isolated_body() {
    let compiled =
        compile_workflow_source(SIMPLE_WORKFLOW, Some(&json!({ "value": 7 })), &agent_api())
            .expect("workflow should compile");

    assert!(compiled.contains(r#"const args = {"value":7};"#));
    assert!(compiled.contains(
        r#"const meta = Object.freeze({"description":"Return structured input","name":"simple"});"#
    ));
    assert!(compiled.contains("const __workflowMain = new __AsyncFunction("));
    assert!(compiled.contains("delete globalThis[name]"));
}

#[test]
fn compile_accepts_single_quoted_metadata() {
    let compiled = compile_workflow_source(
        "export const meta = { name: 'single', description: 'Single quoted' };\nreturn 1;",
        /*args*/ None,
        &agent_api(),
    )
    .expect("single-quoted metadata should compile");

    assert!(compiled.contains("const args = undefined;"));
    assert!(compiled.contains(r#""name":"single""#));
}

#[test]
fn compile_gives_each_v2_workflow_run_a_unique_agent_namespace() {
    let first = compile_workflow_source(SIMPLE_WORKFLOW, /*args*/ None, &v2_agent_api())
        .expect("first workflow should compile");
    let second = compile_workflow_source(SIMPLE_WORKFLOW, /*args*/ None, &v2_agent_api())
        .expect("second workflow should compile");
    let first_namespace = workflow_task_namespace(&first);
    let second_namespace = workflow_task_namespace(&second);

    assert_ne!(first_namespace, second_namespace);
    assert!(first_namespace.starts_with("workflow_"));
    assert!(
        first_namespace
            .chars()
            .all(|character| character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '_')
    );
    assert!(
        first.contains("task_name: `${__workflowTaskNamespace}_agent_${__workflowAgentCount}`")
    );
}

#[test]
fn compile_rejects_missing_or_empty_metadata() {
    assert_eq!(
        compile_workflow_source("return 1", /*args*/ None, &agent_api()),
        Err("workflow must start with `export const meta = { name, description }`".to_string())
    );
    assert_eq!(
        compile_workflow_source(
            "export const meta = { name: '', description: 'No name' }; return 1;",
            /*args*/ None,
            &agent_api(),
        ),
        Err("workflow metadata name and description must be non-empty".to_string())
    );
}
