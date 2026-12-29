//! Правки открытой вкладки: проверка без записи и предложение человеку.

use ro_commands::{Edit, Plan, leftovers, misread_formulas, plan_formulas, warnings};
use ro_documents::DocumentKind;
use ro_storage::Fingerprint;

use super::change::{LABEL, addresses, check_schema, formula_language, shorten};
use super::checks::{check, require};
use super::recognition::recognize;
use super::source::expect_revision;
use super::{Call, Engine, Scope};
use crate::Failure;
use crate::contract::{
    ChangeRequest, Checked, Decision, PreviewResult, ProposeRequest, ProposeResult,
};
use crate::window::{OpenTab, closed_tab};

/// Проверенное предложение агента. Применить его может только окно.
pub struct Draft {
    pub plan: Plan,
    /// Зачем нужна правка, словами агента.
    pub note: Option<String>,
    path: String,
    revision: String,
    warnings: Vec<String>,
    checked: Vec<Checked>,
}

impl Draft {
    /// Ответ агенту. Длинные перечни сокращаются, как в `preview`.
    pub fn result(&self, decision: Decision) -> ProposeResult {
        let preview = self.preview();
        ProposeResult {
            path: self.path.clone(),
            revision: self.revision.clone(),
            decision,
            changes: preview.changes,
            consequences: preview.consequences,
            changes_truncated: preview.changes_truncated,
            replaced: preview.replaced,
            warnings: preview.warnings,
            checked: preview.checked,
        }
    }

    fn preview(&self) -> PreviewResult {
        let mut changes = self.plan.changes.clone();
        let mut consequences = self.plan.consequences.clone();
        let is_truncated = shorten(&mut changes) | shorten(&mut consequences);
        PreviewResult {
            path: Some(self.path.clone()),
            revision: Some(self.revision.clone()),
            changes,
            consequences,
            changes_truncated: is_truncated,
            replaced: self.plan.replaced(),
            warnings: self.warnings.clone(),
            checked: self.checked.clone(),
        }
    }
}

/// Отпечаток предложения: тот же ключ с другой правкой — ошибка.
pub fn proposal_mark(request: &ProposeRequest) -> Fingerprint {
    Fingerprint::of(&serde_json::to_vec(request).unwrap_or_default())
}

impl Engine {
    /// Собирает предложение для вкладки, с которой создан движок.
    pub fn draft(&self, request: &ProposeRequest, call: &Call<'_>) -> Result<Draft, Failure> {
        let tab = self.tab(&request.path)?.ok_or_else(closed_tab)?;
        let scope = Scope {
            language: self.settings().language,
        };
        let change = ChangeRequest {
            revision: Some(request.revision.clone()),
            edits: request.edits.clone(),
            before: request.before.clone(),
            expect: request.expect.clone(),
            // Ответ идет на языке окна, а формулы записал агент.
            formula_language: request
                .formula_language
                .clone()
                .or(request.language.clone()),
            ..ChangeRequest::default()
        };
        let mut draft = self.sketch(tab, &change, scope, call)?;
        // Предложение с невыполненными ожиданиями человеку показывать незачем.
        require(&draft.checked)?;
        draft.note.clone_from(&request.note);
        Ok(draft)
    }

    pub(super) fn preview_tab(
        &self,
        tab: &OpenTab,
        request: &ChangeRequest,
        scope: Scope,
        call: &Call<'_>,
    ) -> Result<PreviewResult, Failure> {
        Ok(self.sketch(tab, request, scope, call)?.preview())
    }

    fn sketch(
        &self,
        tab: &OpenTab,
        request: &ChangeRequest,
        scope: Scope,
        call: &Call<'_>,
    ) -> Result<Draft, Failure> {
        check_schema(request.schema.as_deref())?;
        if request.revision.is_none() {
            return Err(Failure::invalid(
                "укажите revision из inspect",
                "specify the revision returned by inspect",
            ));
        }
        expect_revision(request.revision.as_deref(), &tab.revision, || {
            addresses(&request.edits)
        })?;
        let document = &*tab.document;
        require(&check(document, request.before.as_deref(), scope)?)?;
        let mut edits: Vec<Edit> = self.load_inputs(&request.edits, scope, call)?.edits;
        recognize(document, &tab.scans(), &mut edits, call, scope.language)?;
        call.cancel.check()?;
        let formulas = formula_language(request, scope)?;
        let check_edits = || plan_formulas(document, &edits, LABEL, scope.language, formulas);
        let mut ready = check_edits()?;
        // Ожидания относятся к итогу, поэтому правка проходит и на копии.
        let mut copy = document.clone();
        check_edits()?.apply(&mut copy)?;
        ready.keep_draft(&mut copy);
        let mut warnings = warnings(&copy, scope.language);
        if copy.kind() == DocumentKind::Sheets {
            warnings.extend(misread_formulas(&edits, formulas, scope.language));
        }
        warnings.extend(leftovers(&copy, scope.language));
        Ok(Draft {
            plan: ready,
            note: None,
            path: tab.address.clone(),
            revision: tab.revision.to_string(),
            warnings,
            checked: check(&copy, request.expect.as_deref(), scope)?,
        })
    }
}
