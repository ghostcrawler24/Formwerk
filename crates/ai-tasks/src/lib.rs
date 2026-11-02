//! Der Lauf der Testaufträge gegen Claude (#280): only the test program `tests/claude.rs`,
//! which plays the orders of `fixtures/ai-tasks/` to the real model. It is a crate of its
//! own so that only it builds the adapter `ai-claude` with its HTTP client, and the test
//! builds of the Application Orchestrator have no network (ADR 0008). The library is empty.
