# Копия hayro-font 0.6.0

Исходный код взят с crates.io без изменений, кроме одной функции.

- Пакет: `hayro-font-0.6.0.crate`, SHA-256 `7280853684e279fa21a972f6d7da39df7a4833a055c27fa5af95412b721a6c08`.
- Автор: Laurenz Stampfl, <https://github.com/LaurenzV/hayro>.
- Лицензия: MIT или Apache-2.0, тексты лежат рядом.

## Чем отличается

В `src/true_type.rs` функция `read_widths` принимает `FirstChar` только от 0 до 255, а `LastChar` ограничивает 255. У простого шрифта PDF код символа занимает один байт, поэтому других значений в исправном файле нет.

В оригинале цикл `for _ in 0..fc` добавляет запись для каждого номера до `FirstChar`. Файл меньше килобайта с `/FirstChar 4294967295` занимал всю память. Функция общая для TrueType, Type 1, Type 3 и стандартных шрифтов.

При недопустимом `FirstChar` таблица ширин считается отсутствующей, и ширины берутся из самого шрифта.

## Когда убрать

Когда выйдет версия `hayro-font` с проверкой `FirstChar` и на нее перейдет `hayro-interpret`:

1. Удалите папку `vendor/hayro-font`, раздел `[patch.crates-io]` и `exclude` в корневом `Cargo.toml`.
2. Обновите `hayro` и `hayro-interpret`.
3. Запустите `cargo test --locked -p ro-pdf-format --test font_widths`. Тест проверяет оба случая.
