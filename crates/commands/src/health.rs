//! Предупреждения о состоянии документа.

use ro_calc::{CalculationState, CellKey, ValueSource};
use ro_documents::OpenDocument;
use ro_i18n::{Language, Phrase, tr};
use ro_sheets::Workbook;

/// Больше неподходящих значений листа не считаем.
const MAX_INVALID: usize = 1000;

/// Что пользователю стоит знать до того, как он доверится результату.
pub fn warnings(document: &OpenDocument, language: Language) -> Vec<String> {
    let origin = document.origin().map(|origin| origin.describe(language));
    let notices = document.notices().into_iter();
    let mut output: Vec<String> = origin
        .into_iter()
        .chain(notices.map(|notice| notice.get(language).to_owned()))
        .collect();
    if document.password().is_some() && document.can_lock() {
        let text = language.pick(
            "Документ зашифрован паролем. Копию в этом же формате откроет тот же пароль, у экспорта пароля нет",
            "The document is encrypted. A copy in the same format opens with the same password, exports have no password",
        );
        output.push(text.to_owned());
    }
    match document {
        OpenDocument::Sheets(opened) => {
            let model = opened.session.model();
            output.extend(calculation(model, language));
            output.extend(cells(model, language));
        }
        OpenDocument::Pdf(opened) => {
            let model = opened.session.model();
            output.extend(words(model, language));
            output.extend(marked(model, language));
        }
        _ => {}
    }
    output
}

/// Только то, что касается расчета: почему показанным числам нельзя верить.
/// Чтение повторяет эти предупреждения рядом с ячейками.
pub fn calculation_warnings(document: &OpenDocument, language: Language) -> Vec<String> {
    match document {
        OpenDocument::Sheets(opened) => calculation(opened.session.model(), language),
        _ => Vec::new(),
    }
}

/// Распознанные слова, в которых служба OCR не уверена.
fn words(document: &ro_pdf::Document, language: Language) -> Option<String> {
    let pages = document.pages.iter().enumerate();
    let doubtful: Vec<String> = pages
        .flat_map(|(page, content)| {
            let words = content
                .ocr
                .iter()
                .flat_map(|layer| &layer.words)
                .enumerate();
            words
                .filter(|(_, word)| word.is_doubtful())
                .map(move |(index, word)| format!("{}/w{} {}", page + 1, index + 1, word.text))
        })
        .collect();
    let what = language.pick(
        "сверьте со сканом распознанные слова",
        "check these recognized words against the scan",
    );
    (!doubtful.is_empty()).then(|| list(what, &doubtful, language))
}

/// Отметка сама ничего не удаляет, а выглядит так, будто удаляет.
fn marked(document: &ro_pdf::Document, language: Language) -> Option<String> {
    let count = document.count_marks();
    (count > 0 && !document.redacts).then(|| {
        tr!(
            language,
            "отмечено к удалению, но ещё не удалено: {count}",
            "marked for redaction but not removed yet: {count}"
        )
    })
}

/// Число находок и первые пять из них.
fn list(what: &str, places: &[String], language: Language) -> String {
    let count = places.len();
    let more = if count > 5 { ", …" } else { "" };
    let places = places[..count.min(5)].join(", ");
    tr!(
        language,
        "{what}: {count} ({places}{more})",
        "{what}: {count} ({places}{more})"
    )
}

/// Адреса ячеек одним предупреждением.
fn report(
    output: &mut Vec<String>,
    book: &Workbook,
    cells: &[CellKey],
    what: Phrase,
    language: Language,
) {
    if !cells.is_empty() {
        let places: Vec<String> = cells.iter().map(|key| book.address(*key)).collect();
        output.push(list(what.get(language), &places, language));
    }
}

fn calculation(book: &Workbook, language: Language) -> Vec<String> {
    let (mut stale, mut circular, mut unsupported, mut missing) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for sheet in book.book.sheets() {
        for (cell, _) in sheet.formulas() {
            let key = CellKey::new(sheet.id, cell);
            let view = book.book.view(key);
            match view.state {
                CalculationState::Stale => stale.push(key),
                CalculationState::Circular => circular.push(key),
                CalculationState::Unsupported(_) if view.source == ValueSource::None => {
                    missing.push(key);
                }
                CalculationState::Unsupported(_) => unsupported.push(key),
                CalculationState::Current => {}
            }
        }
    }
    let mut output = Vec::new();
    for (cells, what) in [
        (
            stale,
            Phrase::new("ячейки ждут пересчёта", "cells waiting for recalculation"),
        ),
        (
            circular,
            Phrase::new("циклические ссылки", "circular references"),
        ),
        (
            unsupported,
            Phrase::new(
                "показаны сохранённые значения, функция не вычисляется",
                "saved values are shown, the function is not evaluated",
            ),
        ),
        (
            missing,
            Phrase::new(
                "функция не вычисляется, сохраненного значения в файле нет",
                "the function is not evaluated and the file has no saved value",
            ),
        ),
    ] {
        report(&mut output, book, &cells, what, language);
    }
    output
}

fn cells(book: &Workbook, language: Language) -> Vec<String> {
    let mut output = Vec::new();
    let sheets = book.book.sheets().iter();
    let errors = sheets.flat_map(|sheet| {
        let formulas = sheet.formulas();
        formulas.map(|(cell, _)| CellKey::new(sheet.id, cell))
    });
    let errors: Vec<CellKey> = errors
        .filter(|key| {
            let view = book.book.view(*key);
            view.state == CalculationState::Current && view.value.is_error()
        })
        .collect();
    let what = Phrase::new("формулы с ошибкой", "formulas with an error");
    report(&mut output, book, &errors, what, language);
    let sheets = book.book.sheets().iter();
    let invalid = sheets.flat_map(|sheet| {
        let cells = book.invalid_cells(sheet.id, None, MAX_INVALID, language);
        cells
            .into_iter()
            .map(move |cell| CellKey::new(sheet.id, cell))
    });
    let invalid: Vec<CellKey> = invalid.collect();
    let what = Phrase::new(
        "значения не подходят проверке данных",
        "values do not match the data validation",
    );
    report(&mut output, book, &invalid, what, language);
    output
}
