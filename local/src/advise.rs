//! Prompt-free, read-only checks. An absent local model means an explicitly
//! subscription-only role, never a failed inventory lookup or a fallback.
use crate::{
    Result, Store, learning, live, native,
    ollama::Ollama,
    protocol::{self, *},
    routing,
};

pub fn check(
    db: &Store,
    project: i64,
    task: TaskKind,
    mode: RouteMode,
    enabled: [bool; 3],
    local: Option<&Model>,
    gemini: &str,
) -> Result<RoutePreview> {
    let local_only = mode == RouteMode::LocalOnly;
    if project != db.active()? || (!local_only && !enabled.contains(&true)) {
        return Err("Select a project and subscription candidates.".into());
    }
    if local_only && local.is_none() {
        return Err("Select an exact local model before a local check.".into());
    }
    if !protocol::GEMINI_MODELS.contains(&gemini) {
        return Err("Select a supported Gemini model".into());
    }
    let inventory = local.map(|_| Ollama::loopback().models().unwrap_or_default());
    let local_available = local.zip(inventory.as_ref()).is_some_and(|(model, list)| {
        list.contains(model) && list.iter().filter(|m| m.name == model.name).count() == 1
    });
    let policy = native::read(&db.db)?;
    let check = std::array::from_fn(|i| {
        !local_only
            && (local.is_none() || local_available)
            && enabled[i]
            && native::check(&policy, NATIVE[i], 1).is_ok()
    });
    let reports = if check.contains(&true) {
        live::probe(check)?
    } else {
        [None; 3]
    };
    let policy = native::read(&db.db)?;
    let reserve = policy.settings.reserve_pct;
    let Some(model) = local else {
        let mut preview = routing::subscriptions(mode, task, enabled, &policy, reports);
        let advice = learning::subscriptions(&db.db, project, gemini, &preview, reserve);
        learning::apply_subscriptions(&mut preview, mode, advice);
        return Ok(preview);
    };
    let mut preview = routing::rank(mode, task, enabled, &policy, reports, local_available);
    if !local_only {
        let advice = learning::shadow(&db.db, project, model, gemini, &preview, reserve);
        learning::apply(&mut preview, mode, advice);
    } else if local_available
        && let Some(list) = inventory
        && list.len() > 1
    {
        preview.local_history = Some(learning::local::shadow(&db.db, project, model, &list, task));
    }
    Ok(preview)
}
