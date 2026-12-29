//! Начала строк исходника. Без них номер каждой строки пришлось бы считать с
//! начала файла.

use std::ops::Range;

/// Места сразу за каждым переводом строки. Первая строка начинается с нуля и
/// здесь не записана.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Lines(Vec<usize>);

fn breaks(text: &str, from: usize) -> impl Iterator<Item = usize> {
    text.match_indices('\n').map(move |(at, _)| from + at + 1)
}

impl Lines {
    pub fn new(text: &str) -> Self {
        Self(breaks(text, 0).collect())
    }

    /// Сколько строк начинается не дальше этого места, кроме первой.
    fn until(&self, offset: usize) -> usize {
        self.0.partition_point(|start| *start <= offset)
    }

    /// Номер строки с единицы.
    pub fn of(&self, offset: usize) -> usize {
        self.until(offset) + 1
    }

    /// Диапазон строки без `\n`. Длина текста нужна последней строке.
    pub fn range(&self, line: usize, length: usize) -> Option<Range<usize>> {
        let start = match line.checked_sub(1)? {
            0 => 0,
            index => *self.0.get(index - 1)?,
        };
        let end = self.0.get(line - 1).map_or(length, |next| next - 1);
        Some(start..end)
    }

    /// Повторяет замену текста: меняются только строки внутри нее, остальные
    /// сдвигаются.
    pub fn replace(&mut self, range: Range<usize>, with: &str) {
        let (first, last) = (self.until(range.start), self.until(range.end));
        let added = breaks(with, range.start);
        for start in &mut self.0[last..] {
            *start = *start - range.end + range.start + with.len();
        }
        self.0.splice(first..last, added);
    }
}
