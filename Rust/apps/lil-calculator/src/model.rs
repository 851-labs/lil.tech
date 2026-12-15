//! An immediate-execution desk calculator. A pending operation holds its left
//! operand. Repeated equals instead reuses the last operation's right operand.

#[cfg(test)]
#[path = "model/tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Digit(u8),
    Decimal,
    Clear,
    Sign,
    Percent,
    Divide,
    Multiply,
    Subtract,
    Add,
    Equals,
    Backspace,
}

use Key::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Input {
    Editing,
    Waiting,
    Result(i128),
    Error,
}

#[derive(Debug)]
pub struct Calculator {
    display: String,
    expression: String,
    input: Input,
    pending: Option<(i128, Key)>,
    repeat: Option<(Key, i128)>,
}

impl Default for Calculator {
    fn default() -> Self {
        Self {
            display: "0".into(),
            expression: String::new(),
            input: Input::Editing,
            pending: None,
            repeat: None,
        }
    }
}

impl Calculator {
    pub fn display(&self) -> &str {
        &self.display
    }

    pub fn expression(&self) -> &str {
        &self.expression
    }

    pub fn pending(&self) -> Option<Key> {
        self.pending.map(|(_, op)| op)
    }

    pub fn press(&mut self, key: Key) {
        if matches!(key, Digit(10..)) {
            return;
        }
        if self.input == Input::Error {
            if !matches!(key, Clear | Backspace | Digit(_) | Decimal) {
                return;
            }
            *self = Self::default();
        }
        if self.apply(key).is_none() {
            self.input = Input::Error;
            self.display = "Error".into();
            self.pending = None;
            self.repeat = None;
        }
    }

    fn apply(&mut self, key: Key) -> Option<()> {
        match key {
            Clear => *self = Self::default(),
            Digit(_) | Decimal => {
                self.begin_entry();
                if self.display.bytes().filter(u8::is_ascii_digit).count() < DIGITS {
                    if let Digit(n) = key {
                        if matches!(self.display.as_str(), "0" | "-0") {
                            self.display.pop();
                        }
                        self.display.push(char::from(b'0' + n));
                    } else if !self.display.contains('.') {
                        self.display.push('.');
                    }
                }
            }
            Backspace => {
                if self.input == Input::Editing {
                    self.display.pop();
                    if self.display.is_empty() || self.display == "-" {
                        self.display = "0".into();
                    }
                }
            }
            Sign => {
                if let Input::Result(n) = self.input {
                    self.show(-n)?;
                    self.reset_repeat();
                } else {
                    self.begin_entry();
                    if self.display.starts_with('-') {
                        self.display.remove(0);
                    } else {
                        self.display.insert(0, '-');
                    }
                }
            }
            Percent => {
                let n = self.value();
                let part = match self.pending {
                    Some((base, Add | Subtract)) => {
                        // Split base * n / 100 so a valid percentage can fit even
                        // when multiplying the two operands first would overflow.
                        let whole = (base / 100).checked_mul(n)?;
                        let remainder = (base % 100) * n / 100;
                        divide(whole.checked_add(remainder)?, SCALE)?
                    }
                    _ => divide(n, 100)?,
                };
                self.show(part)?;
                self.reset_repeat();
            }
            Add | Subtract | Multiply | Divide => {
                let mut left = self.value();
                if let Some((a, op)) = self.pending
                    && self.input != Input::Waiting
                {
                    left = self.evaluate(a, op, left)?;
                } else {
                    self.show(left)?;
                }
                self.expression = format!("{} {}", self.display, symbol(key));
                self.pending = Some((left, key));
                self.repeat = None;
                self.input = Input::Waiting;
            }
            Equals => {
                let n = self.value();
                if let Some((left, op)) = self.pending.take() {
                    self.evaluate(left, op, n)?;
                    self.repeat = Some((op, n));
                } else if let Some((op, right)) = self.repeat {
                    self.evaluate(n, op, right)?;
                } else {
                    self.show(n)?;
                }
            }
        }
        Some(())
    }

    fn begin_entry(&mut self) {
        if self.input != Input::Editing {
            self.input = Input::Editing;
            self.display = "0".into();
            self.reset_repeat();
        }
    }

    fn reset_repeat(&mut self) {
        self.repeat = None;
        if self.pending.is_none() {
            self.expression.clear();
        }
    }

    fn value(&self) -> i128 {
        match self.input {
            Input::Result(n) => n,
            Input::Waiting => self.pending.unwrap().0,
            Input::Editing => {
                let text = &self.display;
                let decimals = text.split_once('.').map_or(0, |(_, tail)| tail.len());
                let digits = text.replace('.', "").parse::<i128>().unwrap();
                digits * 10_i128.pow((PLACES - decimals) as u32)
            }
            Input::Error => unreachable!(),
        }
    }

    fn evaluate(&mut self, a: i128, op: Key, b: i128) -> Option<i128> {
        self.expression = format!("{} {} {} =", render(a)?, symbol(op), render(b)?);
        let result = match op {
            Add => a + b,
            Subtract => a - b,
            Multiply => divide(a.checked_mul(b)?, SCALE)?,
            Divide => divide(a * SCALE, b)?,
            _ => unreachable!(),
        };
        self.show(result)
    }

    fn show(&mut self, n: i128) -> Option<i128> {
        self.display = render(n)?;
        let n = if self.display == "0" { 0 } else { n };
        self.input = Input::Result(n);
        Some(n)
    }
}

fn symbol(op: Key) -> &'static str {
    match op {
        Add => "+",
        Subtract => "−",
        Multiply => "×",
        Divide => "÷",
        _ => unreachable!(),
    }
}

// Fixed-point arithmetic keeps decimal input exact. The display has 12 digits
// total while calculations retain 13 fractional places between operations.
const DIGITS: usize = 12;
const PLACES: usize = 13;
const SCALE: i128 = 10_i128.pow(PLACES as u32);
const LIMIT: i128 = 10_i128.pow(DIGITS as u32) * SCALE;

fn divide(a: i128, b: i128) -> Option<i128> {
    let quotient = a.checked_div(b)?;
    if (a % b).abs() * 2 < b.abs() {
        return Some(quotient);
    }
    let rounded = quotient + a.signum() * b.signum();
    // Landing exactly on a display midpoint would make render round away
    // from zero a second time. Stay on the original side of that midpoint.
    let unit = display_unit(rounded.abs());
    Some(if rounded.abs() % unit == unit / 2 {
        quotient
    } else {
        rounded
    })
}

fn display_unit(magnitude: i128) -> i128 {
    let whole_digits = (magnitude / SCALE).checked_ilog10().unwrap_or(0) + 1;
    10_i128.pow(whole_digits + (PLACES - DIGITS) as u32)
}

fn render(n: i128) -> Option<String> {
    let magnitude = n.checked_abs()?;
    if magnitude >= LIMIT {
        return None;
    }
    let unit = display_unit(magnitude);
    let rounded = (magnitude + unit / 2) / unit * unit;
    if rounded >= LIMIT {
        return None;
    }
    let sign = if n < 0 && rounded > 0 { "-" } else { "" };
    let text = format!("{sign}{}.{:0PLACES$}", rounded / SCALE, rounded % SCALE);
    Some(text.trim_end_matches('0').trim_end_matches('.').into())
}
