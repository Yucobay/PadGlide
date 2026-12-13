use crate::logic::{Direction, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Letter { normal: char, shifted: char },
    Shift,
    Space,
    Backspace,
    Enter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub kind: KeyKind,
    pub x: f32,
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Character(char),
    Backspace,
    Enter,
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Keyboard {
    rows: Vec<Vec<Key>>,
    row: usize,
    col: usize,
    shift: bool,
}

fn letter_row(pairs: &[(char, char)], width: f32) -> Vec<Key> {
    pairs
        .iter()
        .enumerate()
        .map(|(i, &(normal, shifted))| Key {
            kind: KeyKind::Letter { normal, shifted },
            x: i as f32 * width,
            width,
        })
        .collect()
}

impl Keyboard {
    pub fn new() -> Self {
        let rows = vec![
            letter_row(
                &[
                    ('1', '!'),
                    ('2', '@'),
                    ('3', '#'),
                    ('4', '-'),
                    ('5', '_'),
                    ('6', '/'),
                    ('7', ':'),
                    ('8', '('),
                    ('9', ')'),
                    ('0', '?'),
                ],
                1.2,
            ),
            letter_row(
                &[
                    ('q', 'Q'),
                    ('w', 'W'),
                    ('e', 'E'),
                    ('r', 'R'),
                    ('t', 'T'),
                    ('y', 'Y'),
                    ('u', 'U'),
                    ('\u{0131}', 'I'),
                    ('o', 'O'),
                    ('p', 'P'),
                    ('\u{011f}', '\u{011e}'),
                    ('\u{00fc}', '\u{00dc}'),
                ],
                1.0,
            ),
            letter_row(
                &[
                    ('a', 'A'),
                    ('s', 'S'),
                    ('d', 'D'),
                    ('f', 'F'),
                    ('g', 'G'),
                    ('h', 'H'),
                    ('j', 'J'),
                    ('k', 'K'),
                    ('l', 'L'),
                    ('\u{015f}', '\u{015e}'),
                    ('i', '\u{0130}'),
                    (',', ';'),
                ],
                1.0,
            ),
            letter_row(
                &[
                    ('z', 'Z'),
                    ('x', 'X'),
                    ('c', 'C'),
                    ('v', 'V'),
                    ('b', 'B'),
                    ('n', 'N'),
                    ('m', 'M'),
                    ('\u{00f6}', '\u{00d6}'),
                    ('\u{00e7}', '\u{00c7}'),
                    ('.', '\''),
                ],
                1.2,
            ),
            vec![
                Key {
                    kind: KeyKind::Shift,
                    x: 0.0,
                    width: 2.0,
                },
                Key {
                    kind: KeyKind::Space,
                    x: 2.0,
                    width: 6.0,
                },
                Key {
                    kind: KeyKind::Backspace,
                    x: 8.0,
                    width: 2.0,
                },
                Key {
                    kind: KeyKind::Enter,
                    x: 10.0,
                    width: 2.0,
                },
            ],
        ];

        Self {
            rows,
            row: 2,
            col: 3, // 'f'
            shift: false,
        }
    }

    pub fn rows(&self) -> &[Vec<Key>] {
        &self.rows
    }

    pub fn selected(&self) -> (usize, usize) {
        (self.row, self.col)
    }

    pub fn shift_on(&self) -> bool {
        self.shift
    }

    pub fn move_selection(&mut self, dir: Direction) {
        match dir {
            Direction::Left => {
                let len = self.rows[self.row].len();
                self.col = if self.col == 0 { len - 1 } else { self.col - 1 };
            }
            Direction::Right => {
                let len = self.rows[self.row].len();
                self.col = (self.col + 1) % len;
            }
            Direction::Up | Direction::Down => {
                let cur = &self.rows[self.row][self.col];
                let center = cur.x + cur.width * 0.5;
                let next_row = match dir {
                    Direction::Up => {
                        if self.row == 0 {
                            self.rows.len() - 1
                        } else {
                            self.row - 1
                        }
                    }
                    Direction::Down => (self.row + 1) % self.rows.len(),
                    _ => unreachable!(),
                };
                let next_col = self.rows[next_row]
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let da = ((a.x + a.width * 0.5) - center).abs();
                        let db = ((b.x + b.width * 0.5) - center).abs();
                        da.total_cmp(&db)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                self.row = next_row;
                self.col = next_col;
            }
        }
    }

    pub fn select(&mut self) -> Output {
        match self.rows[self.row][self.col].kind {
            KeyKind::Letter { normal, shifted } => {
                let ch = if self.shift { shifted } else { normal };
                self.shift = false;
                Output::Character(ch)
            }
            KeyKind::Shift => {
                self.shift = !self.shift;
                Output::None
            }
            KeyKind::Space => Output::Character(' '),
            KeyKind::Backspace => Output::Backspace,
            KeyKind::Enter => Output::Enter,
        }
    }

    pub fn press(&mut self, row: usize, column: usize) -> Output {
        if row < self.rows.len() && column < self.rows[row].len() {
            self.row = row;
            self.col = column;
            self.select()
        } else {
            Output::None
        }
    }
}

impl Default for Keyboard {
    fn default() -> Self {
        Self::new()
    }
}

pub fn placement(monitor: Rect, field: Rect) -> Rect {
    let w = (monitor.width() as f32 * 0.6).round() as i32;
    let h = (monitor.height() as f32 * 0.35).round() as i32;
    let left = monitor.left + (monitor.width() - w) / 2;
    let right = left + w;

    let bottom = Rect {
        left,
        top: monitor.bottom - h,
        right,
        bottom: monitor.bottom,
    };
    let top = Rect {
        left,
        top: monitor.top,
        right,
        bottom: monitor.top + h,
    };

    if bottom.intersects(&field) && !top.intersects(&field) {
        top
    } else {
        bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_capitals() {
        let mut kb = Keyboard::new();
        assert_eq!(kb.press(4, 0), Output::None);
        assert!(kb.shift_on());
        assert_eq!(kb.press(2, 10), Output::Character('\u{0130}'));

        assert_eq!(kb.press(4, 0), Output::None);
        assert!(kb.shift_on());
        assert_eq!(kb.press(1, 7), Output::Character('I'));
    }

    #[test]
    fn shift_lasts_one_letter() {
        let mut kb = Keyboard::new();
        assert_eq!(kb.press(4, 0), Output::None);
        assert!(kb.shift_on());

        assert_eq!(kb.press(4, 1), Output::Character(' '));
        assert!(kb.shift_on());
        assert_eq!(kb.press(4, 2), Output::Backspace);
        assert!(kb.shift_on());

        assert_eq!(kb.press(2, 0), Output::Character('A'));
        assert!(!kb.shift_on());
        assert_eq!(kb.press(2, 0), Output::Character('a'));
    }

    #[test]
    fn row_end_wraps() {
        let mut kb = Keyboard::new();
        assert_eq!(kb.press(1, 11), Output::Character('\u{00fc}'));
        kb.move_selection(Direction::Right);
        assert_eq!(kb.selected(), (1, 0));
        assert_eq!(kb.select(), Output::Character('q'));
    }

    #[test]
    fn navigation_stays_valid() {
        let base = Keyboard::new();
        for (r, row) in base.rows().iter().enumerate() {
            for c in 0..row.len() {
                for dir in [
                    Direction::Up,
                    Direction::Down,
                    Direction::Left,
                    Direction::Right,
                ] {
                    let mut kb = Keyboard::new();
                    kb.press(r, c);
                    for _ in 0..20 {
                        kb.move_selection(dir);
                        let (sr, sc) = kb.selected();
                        assert!(sr < kb.rows().len());
                        assert!(sc < kb.rows()[sr].len());
                    }
                }
            }
        }
    }

    #[test]
    fn placement_at_bottom() {
        let monitor = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let field = Rect {
            left: 400,
            top: 100,
            right: 800,
            bottom: 140,
        };
        let placed = placement(monitor, field);
        assert_eq!(placed.bottom, monitor.bottom);
        assert_eq!(placed.width(), 1152);
        assert_eq!(placed.height(), 378);
    }

    #[test]
    fn placement_at_top_when_field_is_low() {
        let monitor = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let field = Rect {
            left: 700,
            top: 900,
            right: 1100,
            bottom: 940,
        };
        let placed = placement(monitor, field);
        assert_eq!(placed.top, monitor.top);
        assert!(!placed.intersects(&field));
    }

    #[test]
    fn placement_on_left_monitor() {
        let monitor = Rect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let field = Rect {
            left: -1000,
            top: 100,
            right: -600,
            bottom: 140,
        };
        let placed = placement(monitor, field);
        assert!(placed.left >= monitor.left);
        assert!(placed.right <= monitor.right);
        assert!(placed.top >= monitor.top);
        assert!(placed.bottom <= monitor.bottom);
    }

    #[test]
    fn press_out_of_range_is_none() {
        let mut kb = Keyboard::new();
        assert_eq!(kb.press(99, 0), Output::None);
        assert_eq!(kb.press(0, 99), Output::None);
        assert_eq!(kb.selected(), (2, 3));
    }
}
