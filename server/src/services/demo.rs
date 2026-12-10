//! Demo mode (`KUBUNO_DEMO_MODE=1`, set by the core on a public demo).
//!
//! Notes only talks to the core (reminders), never to a user-supplied URL, so
//! nothing has to be refused. In the demo each user gets a notebook and a few
//! fictional notes the first time notes or notebooks are listed.

use kubuno_db::params;
use serde_json::json;
use uuid::Uuid;

use crate::{
    models::{CreateNoteDto, CreateNotebookDto},
    services::{note_service, notebook_service},
    state::AppState,
};

/// One sample note: (title, Markdown body, colour, pinned).
type SeedNote = (&'static str, &'static str, &'static str, bool);

const NOTES: &[SeedNote] = &[
    (
        "Welcome to the demo",
        "# Welcome\n\nThis is a **fictional** note created for the demo.\n\n- Edit it freely\n- Link notes together\n- Everything here is sample data",
        "default",
        true,
    ),
    (
        "Meeting notes: product sync",
        "## Product sync\n\nAttendees: Alex Martin, Sam Dupont (alex@example.com, sam@example.org)\n\n1. Review the roadmap\n2. Pick the release date\n3. Assign follow-ups",
        "default",
        false,
    ),
    (
        "Reading list",
        "- *The Pragmatic Programmer*\n- *Designing Data-Intensive Applications*\n- *The Mythical Man-Month*",
        "default",
        false,
    ),
];

/// Seeds the sample notebook and notes of `user_id` when the user has none yet.
/// A no-op outside demo mode. Failures are logged and ignored.
pub async fn ensure_seed(state: &AppState, user_id: Uuid) {
    if !state.settings.demo_mode {
        return;
    }
    if let Err(e) = seed(state, user_id).await {
        tracing::error!(error = %format!("{e:#}"), user_id = %user_id, "Demo sample notes could not be created");
    }
}

/// Serialises seeding so the parallel first requests of a page load do not seed twice.
static SEED_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn seed(state: &AppState, user_id: Uuid) -> anyhow::Result<()> {
    let _guard = SEED_LOCK.lock().await;
    let notes: i64 = state
        .db
        .fetch_scalar("SELECT COUNT(*) FROM notes.notes WHERE owner_id = $1", params![user_id])
        .await?;
    let notebooks: i64 = state
        .db
        .fetch_scalar("SELECT COUNT(*) FROM notes.notebooks WHERE owner_id = $1", params![user_id])
        .await?;
    if notes > 0 || notebooks > 0 {
        return Ok(());
    }
    let notebook = notebook_service::create_notebook(
        &state.db,
        user_id,
        CreateNotebookDto {
            id: None,
            name: "Demo".to_string(),
            parent_id: None,
            icon: Some("📓".to_string()),
            color: None,
        },
    )
    .await?;
    for (title, body, color, pinned) in NOTES {
        note_service::create_note(
            state,
            user_id,
            CreateNoteDto {
                id: None,
                title: Some((*title).to_string()),
                content: Some((*body).to_string()),
                note_type: None,
                color: Some((*color).to_string()),
                checklist: None,
                notebook_id: Some(notebook.id),
                is_pinned: Some(*pinned),
            },
        )
        .await?;
    }
    note_service::create_note(
        state,
        user_id,
        CreateNoteDto {
            id: None,
            title: Some("Packing checklist".to_string()),
            content: None,
            note_type: Some("checklist".to_string()),
            color: None,
            checklist: Some(json!([
                { "id": "1", "text": "Passport", "checked": true },
                { "id": "2", "text": "Charger", "checked": false },
                { "id": "3", "text": "Umbrella", "checked": false },
            ])),
            notebook_id: Some(notebook.id),
            is_pinned: Some(false),
        },
    )
    .await?;
    tracing::info!(user_id = %user_id, "Demo sample notes created");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_notes_use_reserved_domains_only() {
        for (title, body, _, _) in NOTES {
            assert!(!title.is_empty());
            for word in body.split_whitespace().filter(|w| w.contains('@')) {
                let w = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '@' && c != '.');
                assert!(w.ends_with("example.com") || w.ends_with("example.org"), "{w}");
            }
        }
    }
}
