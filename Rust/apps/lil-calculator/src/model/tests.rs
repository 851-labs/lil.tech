use super::*;

fn keys(input: &str) -> Calculator {
    let mut calc = Calculator::default();
    for c in input.chars() {
        calc.press(match c {
            '0'..='9' => Digit(c as u8 - b'0'),
            '.' => Decimal,
            'c' => Clear,
            '~' => Sign,
            '%' => Percent,
            '/' => Divide,
            '*' => Multiply,
            '-' => Subtract,
            '+' => Add,
            '=' => Equals,
            '<' => Backspace,
            _ => panic!("unknown key {c}"),
        });
    }
    calc
}

fn examples(cases: &[(&str, &str)]) {
    for &(input, expected) in cases {
        assert_eq!(keys(input).display(), expected, "{input}");
    }
}

#[test]
fn typing_preserves_decimal_places_and_allows_corrections() {
    examples(&[
        ("", "0"),
        ("00013..400", "13.400"),
        ("~.00", "-0.00"),
        ("~1<<", "0"),
        ("12.3<<", "12"),
        ("2+34<5=", "37"),
        ("3+~2=", "1"),
        ("4+5=c", "0"),
        ("4+5=.2", "0.2"),
    ]);
    let mut calc = keys("42");
    calc.press(Digit(255));
    assert_eq!(calc.display(), "42");
}

#[test]
fn arithmetic_keeps_decimal_precision_between_operations() {
    examples(&[
        ("0.1+0.2=", "0.3"),
        (".1+.2-.3=", "0"),
        ("1.25*.4=", "0.5"),
        ("~5/2=", "-2.5"),
        ("~2*~3=", "6"),
        ("1/3=", "0.33333333333"),
        ("1/3*3=", "1"),
        ("6/11*11=", "6"),
        ("1/22=*22=", "1"),
        ("2/3=", "0.66666666667"),
        ("0.00000000001/10=", "0"),
    ]);
}

#[test]
fn pending_operator_is_correctable_and_chains_left_to_right() {
    let mut calc = keys("12+*3");
    assert_eq!(calc.pending(), Some(Multiply));
    assert_eq!(calc.expression(), "12 ×");
    calc.press(Equals);
    assert_eq!(calc.display(), "36");
    assert_eq!(calc.expression(), "12 × 3 =");
    assert_eq!(calc.pending(), None);
    calc.press(Equals);
    assert_eq!(calc.expression(), "36 × 3 =");
    assert_eq!(calc.display(), "108");
    calc.press(Digit(7));
    assert_eq!(calc.expression(), "");
    calc.press(Equals);
    assert_eq!(calc.display(), "7");
    examples(&[
        ("2+3*4=", "20"),
        ("8/-3=", "5"),
        ("4+==", "12"),
        ("40/2==", "10"),
        ("10-3==", "4"),
        ("2+3=+4=", "9"),
        ("2+3=c=", "0"),
    ]);
}

#[test]
fn additive_percent_is_relative_to_the_left_operand() {
    examples(&[
        ("75%", "0.75"),
        ("200+10%", "20"),
        ("200+10%=", "220"),
        ("200-10%=", "180"),
        ("200*10%=", "20"),
        ("200/10%=", "2000"),
        ("~150+20%=", "-180"),
        ("19.99+5%=", "20.9895"),
        ("900000000000+10%=", "990000000000"),
        ("~900000000000+10%=", "-990000000000"),
        ("999999999999-100%=", "0"),
        ("1/3+300000000000%", "1000000000"),
    ]);
}

#[test]
fn errors_drop_pending_operations_and_a_new_entry_recovers() {
    let calc = keys("8/0=");
    assert_eq!(calc.display(), "Error");
    assert_eq!(calc.pending(), None);
    assert_eq!(calc.expression(), "8 ÷ 0 =");
    examples(&[
        ("8/0=+=", "Error"),
        ("8/0=7+2=", "9"),
        ("8/0=.5", "0.5"),
        ("8/0=<", "0"),
        ("8/0+c", "0"),
        ("999999999999+1=", "Error"),
        ("999999999999/1=", "999999999999"),
        ("999999999999+100%=", "Error"),
        ("999999999999+999999999999%", "Error"),
        ("999999999999/.00000000001=", "Error"),
        ("999999999999*999999999999=", "Error"),
        ("999999999999*.1=", "99999999999.9"),
        ("12345678901234567", "123456789012"),
    ]);
}

#[test]
fn long_input_streams_stay_bounded() {
    let mut calc = Calculator::default();
    let mut state = 17_u32;
    for _ in 0..20_000 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        calc.press(match state % 22 {
            10 => Decimal,
            11 => Clear,
            12 => Sign,
            13 => Percent,
            14 => Divide,
            15 => Multiply,
            16 => Subtract,
            17 => Add,
            18 | 19 => Equals,
            20 | 21 => Backspace,
            n => Digit(n as u8),
        });
        assert!(calc.display().len() <= 14);
        assert!(calc.expression().chars().count() <= 33);
        assert!(calc.display() == "Error" || calc.display().parse::<f64>().is_ok());
    }
}

#[test]
fn arithmetic_rounds_the_exact_result_once_for_display() {
    examples(&[
        ("6/11=", "0.54545454545"),
        ("~6/11=", "-0.54545454545"),
        ("96/101=", "0.9504950495"),
        ("1/210000000000=", "0"),
        ("1/200000000001=", "0"),
        ("1/200000000000=", "0.00000000001"),
        ("0.00000000001*.48=", "0"),
        ("0.00000000048%", "0"),
    ]);
}
