//! What the game keeps to in all its shops (441 of its own and 315 of the DLC's in 2.07), kept in those mods change too,
//! whatever the mods say:
//! - Rows that can be bought come first, each is numbered by its place, and the shop knows how many can be bought and sold.
//! - What is one of a kind (it can be bought back once lost) is so in one shop. Others may sell it, as ordinary goods.
//! - A shop that sells what only a DLC has is in the DLC's table.

use super::info::{number, Editor, Table, ROWS};
use super::record::{self, Part, Why};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// What is asked of the game about what its shops sell.
#[derive(Clone, Copy)]
pub struct Goods<'a> {
    /// The parts of the table without any change.
    pub own: &'a [Table],
    /// The items that only the DLC with this part of the table has.
    pub of_dlc: &'a dyn Fn(usize) -> Result<HashSet<u64>, Why>,
}

/// A row's item, and whether it is one of a kind, by its path.
const ITEM: &str = "drop_info_data.key_raw";
const ONE: &str = "is_restore_item";

impl Editor<'_> {
    /// Makes the shops that changed as the game has its own.
    pub(super) fn finish_shops(&mut self) -> Result<(), Why> {
        let shops = std::mem::take(&mut self.shops);
        for &(part, at) in &shops {
            self.parts[part].records[at].bytes = self.numbered(&self.parts[part].records[at].bytes)?;
        }
        if let Some(goods) = self.goods.filter(|_| !shops.is_empty()) {
            self.leave_one(&shops, goods.own)?;
            self.sell_in_dlcs(&shops, goods)?;
        }
        Ok(())
    }

    /// What `shop` sells: each row's item, and where it says whether that is one of a kind.
    fn sold(&self, shop: &[u8]) -> Result<Vec<(u64, usize)>, Why> {
        let parts = self.read(shop)?;
        let row = |row: usize| {
            let item = record::find(&format!("{ROWS}[{row}].{ITEM}"), &parts, shop).ok()?;
            let one = record::find(&format!("{ROWS}[{row}].{ONE}"), &parts, shop).ok()?;
            Some((record::number_in(item.shape, shop)?, one.range().start))
        };
        Ok((0..record::items(ROWS, &parts, shop).len()).filter_map(row).collect())
    }

    /// The items that are one of a kind in `shop`.
    fn ones(&self, shop: &[u8]) -> Result<HashSet<u64>, Why> {
        Ok(self.sold(shop)?.into_iter().filter(|(_, one)| shop[*one] != 0).map(|(item, _)| item).collect())
    }

    /// Leaves what is one of a kind so in one shop alone: in the game's, else in the first of those that mods sell it in.
    /// (DMM takes it out of the others. The game sells a few in others too, as ordinary goods, so here they stay.)
    fn leave_one(&mut self, shops: &BTreeSet<(usize, usize)>, own: &[Table]) -> Result<(), Why> {
        let mut new: BTreeMap<u64, Vec<(usize, usize)>> = BTreeMap::new();
        for &(part, at) in shops {
            let shop = &self.parts[part].records[at];
            let before = own.get(part).and_then(|own| own.record(shop.key));
            let before = before.map(|before| self.ones(before)).transpose()?.unwrap_or_default();
            for item in self.ones(&shop.bytes)?.difference(&before) {
                new.entry(*item).or_default().push((part, at));
            }
        }
        if new.is_empty() {
            return Ok(());
        }
        let mut holders: HashMap<u64, u64> = HashMap::new();
        for (part, table) in self.parts.iter().enumerate() {
            for (at, shop) in table.records.iter().enumerate() {
                // (reading one takes long: only those that have the number of one of them somewhere)
                let has_any = shop.bytes.windows(4).any(|b| number(b, 0, 4).is_some_and(|n| new.contains_key(&n)));
                if !has_any {
                    continue;
                }
                for item in self.ones(&shop.bytes)? {
                    if new.get(&item).is_some_and(|new| !new.contains(&(part, at))) {
                        holders.entry(item).or_insert(shop.key);
                    }
                }
            }
        }
        for (item, places) in new {
            let first = places.first().map(|&(part, at)| self.parts[part].records[at].key);
            let holder = holders.get(&item).copied().or(first);
            for (part, at) in places {
                if Some(self.parts[part].records[at].key) == holder {
                    continue;
                }
                let sold = self.sold(&self.parts[part].records[at].bytes)?;
                for (_, one) in sold.into_iter().filter(|(sold, _)| *sold == item) {
                    self.parts[part].records[at].bytes[one] = 0;
                }
            }
        }
        Ok(())
    }

    /// Puts the game's own shops that sell what only a DLC has into the DLC's table too, where they aren't yet.
    fn sell_in_dlcs(&mut self, shops: &BTreeSet<(usize, usize)>, goods: Goods) -> Result<(), Why> {
        let of_game: Vec<usize> = shops.iter().filter(|(part, _)| *part == 0).map(|(_, at)| *at).collect();
        for part in 1..self.parts.len() {
            let is_there = |at: &usize| self.parts[part].record(self.parts[0].records[*at].key).is_some();
            let others: Vec<usize> = of_game.iter().copied().filter(|at| !is_there(at)).collect();
            if others.is_empty() {
                continue;
            }
            let items = (goods.of_dlc)(part)?;
            for at in others {
                let shop = &self.parts[0].records[at];
                if self.sold(&shop.bytes)?.iter().any(|(item, _)| items.contains(item)) {
                    let (key, name, bytes) = (shop.key, shop.name.clone(), shop.bytes.clone());
                    self.only = Some(part);
                    self.put(key, &name, &bytes)?;
                }
            }
        }
        Ok(())
    }

    /// Whether the shop's `row` sells an item that a mod adds. (It can't be there to be bought back after it was lost, which
    /// is what `is_restore_item` is for: DMM takes that from it too, and leaves it to the game's own.)
    fn is_new(&self, shop: &[u8], parts: &[Part], row: &str) -> bool {
        let item = record::find(&format!("{row}.{ITEM}"), parts, shop).ok();
        let item = item.and_then(|place| record::number_in(place.shape, shop));
        self.items.zip(item).is_some_and(|(items, item)| items.contains(&item))
    }

    /// A shop with its rows numbered as in every shop of the game, whatever the mods that added some say: a row's
    /// stock index is its place, the index saves know it by is its own, and the shop knows how many can be bought and
    /// sold. First come those that can be bought, as in all 441 shops of the game's 2.07.
    pub(super) fn numbered(&self, shop: &[u8]) -> Result<Vec<u8>, Why> {
        let parts = self.read(shop)?;
        let places = record::items(ROWS, &parts, shop);
        let is_bought = |row: &usize| {
            let place = record::find(&format!("{ROWS}[{row}].is_stock_buyable"), &parts, shop);
            place.is_ok_and(|place| shop[place.range()] != [0])
        };
        let (mut order, others): (Vec<usize>, Vec<usize>) = (0..places.len()).partition(is_bought);
        order.extend(others);
        let ordered = match (places.first(), places.last()) {
            (Some(first), Some(last)) => {
                let rows: Vec<&[u8]> = order.iter().map(|row| &shop[places[*row].clone()]).collect();
                [&shop[..first.start], &rows.concat(), &shop[last.end..]].concat()
            }
            _ => shop.to_vec(),
        };
        let shop = &ordered[..];
        let (mut bytes, parts) = (shop.to_vec(), self.read(shop)?);
        let at = |path: &str| record::find(path, &parts, shop).map(|place| place.range());
        let mut put = |path: &str, value: u64| {
            let range = at(path)?;
            let value = value.to_le_bytes();
            let len = range.len().min(value.len());
            bytes[range].copy_from_slice(&value[..len]);
            Ok::<_, Why>(())
        };
        let rows = places.len();
        let get = |path: &str| Ok::<_, Why>(number(shop, at(path)?.start, at(path)?.len()).unwrap_or_default());
        let row = |row: usize, field: &str| format!("{ROWS}[{row}].{field}");
        let saves = (0..rows).map(|i| get(&row(i, "important_save_index"))).collect::<Result<Vec<_>, _>>()?;
        let (mut taken, mut next) = (HashSet::new(), saves.iter().max().map_or(0, |max| max + 1));
        let (mut bought, mut sold) = (0, 0);
        for (i, save) in saves.into_iter().enumerate() {
            put(&row(i, "stock_index"), i as u64)?;
            if self.is_new(shop, &parts, &format!("{ROWS}[{i}]")) {
                put(&row(i, ONE), 0)?;
            }
            if !taken.insert(save) {
                put(&row(i, "important_save_index"), next)?;
                next += 1;
            }
            bought += u64::from(get(&row(i, "is_stock_buyable"))? != 0);
            sold += u64::from(get(&row(i, "is_stock_sellable"))? != 0);
        }
        put("buyable_stock_count", bought)?;
        put("sellable_stock_count", sold)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::info::tests::shop;
    use crate::tables::info::Record;
    use serde_json::json;

    /// A shop: its key, how many can be bought and sold, and its rows (number, save number, sold, bought, to be bought back,
    /// item).
    fn shop_of(key: u8, head: [u8; 2], rows: &[[u8; 6]]) -> Vec<u8> {
        let rows: Vec<u8> = rows.iter().flat_map(|row| [&row[..], &[0; 3]].concat()).collect();
        let len = u8::try_from(rows.len() / 9).unwrap();
        [&[key, 0, 0, 0, 0, 0, 0, 0][..], &head, &[len, 0, 0, 0], &rows].concat()
    }

    /// A table of shops, by key and rows, numbered from `first` up.
    fn table(first: u8, shops: &[(u8, &[[u8; 6]])]) -> Table {
        let record = |(i, (key, rows)): (u8, &(u8, &[[u8; 6]]))| {
            let count = |at: usize| u8::try_from(rows.iter().filter(|row| row[at] != 0).count()).unwrap();
            let mut bytes = shop_of(*key, [count(3), count(2)], rows);
            bytes[4] = i;
            Record { key: (*key).into(), name: format!("Shop{key}").into(), bytes }
        };
        Table::of(2, 4, (first..).zip(shops).map(record).collect())
    }

    /// What the shop `key` sells, and whether it is one of a kind.
    fn sold(table: &Table, key: u64) -> Vec<(u8, bool)> {
        table.record(key).unwrap()[14..].chunks(9).map(|row| (row[5], row[4] != 0)).collect()
    }

    fn row(item: u8, one: u8) -> serde_json::Value {
        json!({"stock_index": 0, "important_save_index": 0, "is_stock_sellable": 0, "is_stock_buyable": 1,
            "is_restore_item": one, "drop_info_data": {"key_raw": item, "none": null}})
    }

    fn sells(key: u8, items: &[(u8, u8)]) -> serde_json::Value {
        let rows: Vec<_> = items.iter().map(|(item, one)| row(*item, *one)).collect();
        json!({"op": "list_append", "key": key, "field": "stock_data_list", "new": rows})
    }

    #[test]
    fn what_is_one_of_a_kind_is_so_in_one_shop() {
        let own = [table(0, &[(1, &[[0, 0, 0, 1, 1, 7]]), (2, &[[0, 0, 0, 1, 0, 8]]), (3, &[[0, 0, 0, 1, 1, 6]])])];
        let none = |_| Ok(HashSet::new());
        let made = |changes: &[serde_json::Value]| {
            let mut editor = Editor::new(own.to_vec(), &shop);
            editor.goods = Some(Goods { own: &own, of_dlc: &none });
            for change in changes {
                editor.edit("One", change).unwrap();
            }
            let made = editor.done().unwrap().remove(0);
            made.each().map(|(key, ..)| sold(&made, key)).collect::<Vec<_>>()
        };
        // (the game's own stays so, whether its shop changed or not; of those only mods have, the first)
        let (six, seven, eight) = ((6, true), (7, true), (8, false));
        assert_eq!(made(&[sells(2, &[(7, 1)])]), [vec![seven], vec![eight, (7, false)], vec![six]]);
        assert_eq!(
            made(&[sells(1, &[(6, 1), (9, 1)]), sells(3, &[(9, 1), (7, 1)])]),
            [vec![seven, (6, false), (9, true)], vec![eight], vec![six, (9, false), (7, false)]]
        );
        // (a copy of a shop, and one that has it now instead of the game's)
        let copy = json!({"op": "clone_record", "source_key": 1, "new_key": 4});
        assert_eq!(made(std::slice::from_ref(&copy))[3], [(7, false)]);
        assert_eq!(made(&[copy, json!({"op": "delete_record", "key": 1})]).last().unwrap(), &[seven]);
    }

    #[test]
    fn a_shop_with_goods_of_a_dlc_is_in_its_table() {
        let own = [
            table(0, &[(1, &[[0, 0, 0, 1, 0, 7]]), (2, &[[0, 0, 0, 1, 0, 8]]), (3, &[[0, 0, 0, 1, 0, 6]])]),
            table(3, &[(3, &[[0, 0, 0, 1, 0, 6]])]),
        ];
        let of_dlc = |part| Ok(HashSet::from([u64::from(part == 1) * 50]));
        let mut editor = Editor::new(own.to_vec(), &shop);
        editor.goods = Some(Goods { own: &own, of_dlc: &of_dlc });
        for change in [sells(1, &[(50, 0)]), sells(2, &[(9, 0)]), sells(3, &[(50, 0)])] {
            editor.edit("One", &change).unwrap();
        }
        let made = editor.done().unwrap();
        assert_eq!(made[1].each().map(|(key, ..)| key).collect::<Vec<_>>(), [3, 1], "not the one without");
        let (game, dlc) = (made[0].record(1).unwrap(), made[1].record(1).unwrap());
        assert_eq!((game[4], dlc[4]), (0, 4), "numbered after the DLC's");
        assert_eq!(game[8..], dlc[8..]);
        assert_eq!(sold(&made[1], 1), [(7, false), (50, false)]);
    }

    #[test]
    fn a_shops_rows_are_in_the_games_order() {
        // (number, save number, sold, bought, to be bought back, item)
        let rows = [[0, 0, 0, 1, 1, 7], [1, 1, 1, 0, 0, 8], [9, 1, 0, 1, 1, 9], [9, 4, 0, 1, 1, 7]];
        let mut editor = Editor::new(Vec::new(), &shop);
        let new = HashSet::from([9]);
        editor.items = Some(&new);
        let after = [[0, 0, 0, 1, 1, 7], [1, 1, 0, 1, 0, 9], [2, 4, 0, 1, 1, 7], [3, 5, 1, 0, 0, 8]];
        assert_eq!(editor.numbered(&shop_of(1, [1, 1], &rows)).unwrap(), shop_of(1, [3, 1], &after));

        // (a shop mods add is one too)
        let record = Record { key: 1, name: b"Shop".to_vec(), bytes: shop_of(1, [1, 1], &rows) };
        let mut editor = Editor::new(vec![Table::of(2, 4, vec![record])], &shop);
        editor.items = Some(&new);
        editor.edit("One", &json!({"op": "clone_record", "source_key": 1, "new_key": 2})).unwrap();
        let made = editor.done().unwrap().remove(0);
        assert_eq!(made.records[0].bytes, shop_of(1, [1, 1], &rows), "the game's own stays");
        assert_eq!(made.records[1].bytes[8..], shop_of(1, [3, 1], &after)[8..]);
    }
}
