// Standalone test driver compiled with the generated bindings in a temporary directory.
#![allow(unused_variables,unused_mut,unused_assignments,dead_code)]
#[derive(Debug)]
pub enum StaticError {
    DivisionByZero,
    InvalidBounds,
}
include!("native.rs");
include!("cases.rs");
fn main() {
    for code in 0..=0x10ffff {
        if string_util::is_whitespace(code).unwrap() {
            print!("{code} ");
        }
    }
    println!();
    let mut lines=String::new();
    for line in include_str!("cases.txt").lines() {
        let mut fields=line.split_whitespace();
        let index=fields.next().unwrap().parse().unwrap();
        let values=fields.map(|v|v.parse::<i64>().unwrap()).collect::<Vec<_>>();
        let result=call(index,&values);
        use std::fmt::Write;
        match result {
            Ok(v)=>writeln!(&mut lines,"{v}").unwrap(),
            Err(e)=>writeln!(&mut lines,"{e:?}").unwrap(),
        }
    }
    print!("{lines}");
}
