//! Английская формула в русской записи. `=SUM(1,2)` разбирается без ошибки, но
//! запятая в ней - десятичный знак: выходит 1,2 вместо 3.

use ro_i18n::Language;

use super::locale::FormulaLocale;
use crate::catalog;

/// Функция с английским именем и число с запятой в ее аргументах.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misread {
    pub function: String,
    pub number: String,
}

/// Первое подозрительное число. У функций с одинаковым именем на обоих языках
/// (`ABS`, `LN`) намерение неизвестно, поэтому их не называем.
pub fn misread_number(text: &str, locale: Language) -> Option<Misread> {
    if locale.decimal() != ',' {
        return None;
    }
    let mut functions: Vec<Option<&str>> = Vec::new();
    let mut quote = None;
    let mut word = 0;
    let bytes = text.as_bytes();
    let is_word = |symbol: char| symbol.is_alphanumeric() || matches!(symbol, '_' | '.' | '$');
    for (at, symbol) in text.char_indices() {
        if let Some(open) = quote {
            if symbol == open {
                quote = None;
            }
            word = at + symbol.len_utf8();
            continue;
        }
        match symbol {
            '"' | '\'' => quote = Some(symbol),
            '(' => functions.push(english(&text[word..at])),
            ')' => {
                functions.pop();
            }
            ',' => {
                let left = &text[word..at];
                let right = bytes[at + 1..].iter();
                let right = right.take_while(|own| own.is_ascii_digit()).count();
                let is_number = !left.is_empty() && left.bytes().all(|own| own.is_ascii_digit());
                let function = functions.iter().rev().flatten().next();
                if let (true, true, Some(function)) = (is_number, right > 0, function) {
                    return Some(Misread {
                        function: (*function).to_owned(),
                        number: text[word..at + 1 + right].to_owned(),
                    });
                }
            }
            _ => {}
        }
        if !is_word(symbol) {
            word = at + symbol.len_utf8();
        }
    }
    None
}

fn english(name: &str) -> Option<&str> {
    let entry = catalog::find(&name.to_uppercase())?;
    (entry.name != entry.russian).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_english_functions_with_decimal_commas_are_suspicious() {
        let find = |text: &str| {
            let found = misread_number(text, Language::Russian);
            found.map(|own| (own.function, own.number))
        };
        let pair = |function: &str, number: &str| Some((function.to_owned(), number.to_owned()));
        assert_eq!(find("=SUM(1,2)"), pair("SUM", "1,2"));
        assert_eq!(find("=СУММ(A1;sum(B1;(10,25+1)))"), pair("sum", "10,25"));
        assert_eq!(find("=IF(A1>0,1;2)"), pair("IF", "0,1"));
        for usual in [
            "=СУММ(1,2)",
            "=SUM(1;2)",
            "=ABS(1,2)",
            "=1,2+SUM(1;2)",
            "=SUM(A1;\"1,2\")",
            "=SUM('1,2'!A1)",
            "=НЕИЗВЕСТНО(1,2)",
        ] {
            assert_eq!(find(usual), None, "{usual}");
        }
        assert_eq!(misread_number("=SUM(1,2)", Language::English), None);
    }
}
