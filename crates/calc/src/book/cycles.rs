//! Поиск циклов по областям, которые читают формулы. Нужен открытой книге:
//! в файле у такой ячейки записано обычное число.

use std::collections::BTreeMap;

use super::{Book, Content};
use crate::address::{Area, Cell, CellKey, SheetId};

/// Занятые формулами ячейки: строки каждого столбца и формула, которая
/// отвечает за значение.
#[derive(Default)]
struct Places(BTreeMap<(SheetId, u32), BTreeMap<u32, Cell>>);

impl Places {
    fn insert(&mut self, key: CellKey, owner: Cell) {
        let column = self.0.entry((key.sheet, key.cell.column)).or_default();
        column.insert(key.cell.row, owner);
    }

    fn remove(&mut self, key: CellKey) {
        let place = (key.sheet, key.cell.column);
        if let Some(column) = self.0.get_mut(&place) {
            column.remove(&key.cell.row);
            if column.is_empty() {
                self.0.remove(&place);
            }
        }
    }

    /// Формула первой занятой ячейки области.
    fn first_in(&self, area: &Area) -> Option<CellKey> {
        let range = area.range;
        let columns = (area.sheet, range.start.column)..=(area.sheet, range.end.column);
        self.0.range(columns).find_map(|(_, rows)| {
            let (_, owner) = rows.range(range.start.row..=range.end.row).next()?;
            Some(CellKey::new(area.sheet, *owner))
        })
    }

    fn any(&self) -> Option<CellKey> {
        let ((sheet, _), rows) = self.0.first_key_value()?;
        let (_, owner) = rows.first_key_value()?;
        Some(CellKey::new(*sheet, *owner))
    }
}

impl Book {
    /// Формулы, через которые область чтения замыкается на саму себя. В каждом
    /// цикле есть хотя бы одна из них. Лишние тоже возможны: `ROW(A1)` в `A1`
    /// значение не читает, поэтому окончательный ответ дает расчет.
    ///
    /// Каждая ячейка посещается один раз, а не для каждой формулы, которая ее
    /// читает: у нарастающих итогов таких пар были бы миллионы.
    pub(super) fn suspected_cycles(&self) -> Vec<CellKey> {
        let (mut fresh, mut active) = (Places::default(), Places::default());
        for sheet in &self.sheets {
            for (column, rows) in &sheet.columns {
                for (row, record) in rows {
                    let cell = Cell::new(*row, *column);
                    match record.content {
                        Content::Formula(_) => fresh.insert(CellKey::new(sheet.id, cell), cell),
                        Content::Spilled(owner) => {
                            fresh.insert(CellKey::new(sheet.id, cell), owner);
                        }
                        Content::Constant => {}
                    }
                }
            }
        }
        let mut found = Vec::new();
        while let Some(start) = fresh.any() {
            let mut path = Vec::new();
            let mut next = Some(start);
            loop {
                if let Some(key) = next.take() {
                    for cell in self.occupied_by(key) {
                        fresh.remove(cell);
                        active.insert(cell, key.cell);
                    }
                    path.push((key, 0));
                }
                let Some((key, at)) = path.last_mut() else {
                    break;
                };
                let Some(area) = self.graph.precedents(*key).get(*at) else {
                    for cell in self.occupied_by(*key) {
                        active.remove(cell);
                    }
                    path.pop();
                    continue;
                };
                next = fresh.first_in(area);
                if next.is_none() {
                    if active.first_in(area).is_some() && found.last() != Some(key) {
                        found.push(*key);
                    }
                    *at += 1;
                }
            }
        }
        found
    }

    /// Ячейка с формулой и ячейки, куда разлит ее результат.
    fn occupied_by(&self, key: CellKey) -> Vec<CellKey> {
        let mut output = vec![key];
        if let (Some(range), Some(sheet)) = (self.spill_range(key), self.sheet(key.sheet)) {
            let cells = sheet.records_in(range);
            let own = cells.filter(|(_, record)| record.content == Content::Spilled(key.cell));
            output.extend(own.map(|(cell, _)| CellKey::new(key.sheet, cell)));
        }
        output
    }
}
