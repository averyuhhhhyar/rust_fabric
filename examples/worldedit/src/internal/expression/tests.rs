// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

struct Blocks;
impl Environment for Blocks {
    fn query(&self, space: QuerySpace, [x, y, _]: [f64; 3]) -> (i32, i32) {
        let scale = match space {
            QuerySpace::World => 1,
            QuerySpace::Absolute => 10,
            QuerySpace::Relative => 100,
        };
        (x.floor() as i32 * scale, y.floor() as i32 * scale)
    }
}

fn check(source: &str, expected: f64) {
    let mut expression = Expression::compile(source, &[]).unwrap();
    assert_eq!(
        expression.evaluate(&[], &Blocks).unwrap(),
        expected,
        "{source}"
    );
    expression.optimize();
    assert_eq!(
        expression.evaluate(&[], &Blocks).unwrap(),
        expected,
        "{source} after optimization"
    );
}

#[test]
fn operator_precedence_short_circuit_and_side_effects() {
    for (source, expected) in [
        ("2^3**2", 64.),
        ("-2^2", 4.),
        ("3*-4", -12.),
        ("a=0; b=a++; a+b", 1.),
        ("a=0; b=++a; a+b", 2.),
        ("a=4; b=a--; a+b", 7.),
        ("a=4; b=--a; a+b", 6.),
        ("a=b=2; b^=3; a+=b; a", 10.),
        ("a=2; a*=4; a%=3; a/=2", 1.),
        ("a=0; 2 || ++a; a", 0.),
        ("a=0; false && ++a; a", 0.),
        ("1 && 5 || 7", 5.),
        ("!(-1)", 0.),
        ("~1.9", -2.),
        ("1.2<<4.2", 16.),
        ("16.9>>2.1", 4.),
        ("1<<65", 2.),
        ("1~=0.999999999", 1.),
        ("1~=0.9", 0.),
        ("(-1)!", 0.),
        ("2000!", f64::INFINITY),
        ("true ? false ? 1 : 2 : 3", 2.),
        ("false ? 1 : true ? 2 : 3", 2.),
        ("round(-1.5)", -1.),
        ("round(1.5)", 2.),
        ("max(min(3,4),5,4)", 5.),
        ("atan2(3,4)", 3f64.atan2(4.)),
    ] {
        check(source, expected)
    }
}

#[test]
fn loops_nested_returns_fallthrough_and_branch_binding() {
    check("if (1) if (0) x=4; else y=5; y", 5.);
    check("a=0; for(i=0;i<5;++i){if(a>1)continue; ++a;} a", 2.);
    check("y=0; for(i=1,5){ y*=10; y+=i; } y", 12345.);
    check("a=0;while(1){++a; if(a==4) break;} a", 4.);
    check("a=0;c=5;do{++a;if(a<5)continue;--c;}while(c>0);a", 9.);
    check("for(c=1,5){if(c==4)return c;} return 10;", 4.);
    check("a=0;switch(1){case 1:a+=1;case 2:a+=2;default:a+=4} a", 7.);
    check(
        "a=0;switch(2){case 1:a+=1;case 2:a+=2;break;default:a+=4} a",
        2.,
    );
}

#[test]
fn variable_outputs_and_query_arguments() {
    check("a=1;b=2;query(3,4,5,a,b);a==3 && b==4", 1.);
    check("a=1;b=2;queryAbs(3,4,5,a*1,b*1);a==1 && b==2", 1.);
    check("a=1;b=2;queryRel(3,4,5,(a),(b));a==300 && b==400", 1.);
    check("queryRel(3,4,5,-1,400)", 1.);
    check("x=1;y=0;rotate(x,y,pi/2);swap(x,y);x", 1.);
    let mut program = Expression::compile(
        "data=(32+15/2/pi*atan2(x,y))%16; (0.75-sqrt(x^2+y^2))^2+z^2 < 0.25^2",
        &["x", "y", "z"],
    )
    .unwrap();
    program.optimize();
    assert_eq!(program.evaluate(&[0.75, 0., 0.], &()).unwrap(), 1.);
    assert_eq!(program.slot_value("data"), Some(3.75));
    assert_eq!(program.evaluate(&[0., 0., 0.], &()).unwrap(), 0.);
    assert_eq!(program.slot_value("data"), Some(0.));
}

#[test]
fn errors_preserve_source_positions_and_guard_game_thread() {
    for (source, pos) in [
        ("#", 0),
        ("x", 0),
        ("x()", 0),
        ("return", 6),
        ("atan2(1)", 0),
        ("atan2(1,2,3)", 0),
        ("rotate(1,2,3)", 7),
    ] {
        let error = Expression::compile(source, &[]).err().unwrap();
        assert_eq!(error.position, pos, "{source}");
    }
    for (source, expected) in [
        ("pi++", "'pi' is not a variable"),
        (
            "rotate(1,2,3)",
            "Function 'rotate' requires a variable in parameter 0",
        ),
        (
            "x=2;swap(x,3)",
            "Function 'swap' requires a variable in parameter 1",
        ),
        ("a*=5", "not initialized yet"),
        ("while(1)1", "exceeded 256 iterations"),
        ("switch(1){case 1:continue;}", "continue in a switch"),
        ("switch(1){case 1:1;case 1:2;}", "Duplicate cases"),
        ("switch(1){default:1;default:2;}", "Duplicate default cases"),
    ] {
        let error = Expression::compile(source, &[])
            .and_then(|mut p| p.evaluate(&[], &()))
            .unwrap_err();
        assert!(error.message.contains(expected), "{source}: {error}");
    }
    let mut nested = Expression::compile("for(i=0,255){for(j=0,255){ln(pi)}}", &[]).unwrap();
    assert_eq!(
        nested.evaluate_with_timeout(&[], &(), 0).unwrap_err().kind,
        ErrorKind::Timeout
    );
    assert!(Expression::compile(&"(".repeat(10000), &[]).is_err());
}

#[test]
fn ieee_special_values_match_before_and_after_folding() {
    for (source, expected) in [
        ("-0 && 1", 0f64),
        ("1 / (-0 && 1)", f64::INFINITY),
        ("0 || -0", -0.),
        ("1 && -0", -0.),
        ("min(-0,0)", -0.),
        ("min(0,-0)", -0.),
        ("max(-0,0)", 0.),
        ("max(0,-0)", 0.),
        ("(-0)^3", -0.),
        ("(-0)^-3", f64::NEG_INFINITY),
        ("(0/0)^0", 1.),
    ] {
        let mut expression = Expression::compile(source, &[]).unwrap();
        for _ in 0..2 {
            assert_eq!(
                expression.evaluate(&[], &()).unwrap().to_bits(),
                expected.to_bits(),
                "{source}"
            );
            expression.optimize();
        }
    }
    for source in [
        "1^(0/0)",
        "(-1)^(1/0)",
        "1^(-1/0)",
        "max(0,0/0)",
        "min(0/0,0)",
    ] {
        let mut expression = Expression::compile(source, &[]).unwrap();
        for _ in 0..2 {
            assert!(expression.evaluate(&[], &()).unwrap().is_nan(), "{source}");
            expression.optimize();
        }
    }
}

#[test]
fn diagnostics_report_antlr_columns_and_loop_body_positions() {
    for (source, column) in [
        ("1;\n  #", 2),
        ("1;\r\n x", 1),
        ("return \n ", 1),
        ("while(1) 2", 9),
        ("while(1)\n  {1}", 2),
        ("do\n  2;while(1)", 2),
        ("for(i=0,300)\n  1", 2),
        ("for(i=0;i<300;i++)\n  1", 2),
        ("switch(1){case 1:\n  continue;}", 2),
        ("switch(1){default:\n   continue;}", 3),
    ] {
        let error = Expression::compile(source, &[])
            .and_then(|mut p| p.evaluate(&[], &()))
            .unwrap_err();
        assert_eq!(error.position, column, "{source}: {error}");
    }
}

#[test]
fn balanced_depth_and_long_flat_chains_are_bounded_on_a_small_stack() {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            for (open, close) in [("(", ")"), ("{", "}"), ("sin(", ")")] {
                let source = format!("{}1{}", open.repeat(10_000), close.repeat(10_000));
                let error = Expression::compile(&source, &[]).err().unwrap();
                assert!(error.message.contains("nested too deeply"), "{error}");
            }
            check(&format!("{}1", "1+".repeat(10_000)), 10001.);
            check(&format!("x=0;{}0;x", "0 && x++ || ".repeat(1500)), 0.);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn malformed_expressions_report_the_first_offending_token() {
    for (source, column, fragment) in [
        ("a=0;\n a=(1+2; b=3", 7, "(1+2;"),
        ("a=0; a=\n    ~;", 5, "~;"),
        ("1+(2;3", 4, "+(2;"),
        ("x=(1,3);", 4, "(1,"),
        ("sin(~)", 5, "(~)"),
        ("((1+));", 4, "((1+)"),
        ("a=x+;", 4, "+;"),
    ] {
        let error = Expression::compile(source, &[]).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Parser, "{source}");
        assert_eq!(error.position, column, "{source}");
        assert_eq!(
            error.message,
            format!(
                "Parser error at {}: no viable alternative at input '{fragment}'",
                column + 1
            )
        );
    }

    for (source, column, detail) in [
        (
            "if(0,1/0,-0)",
            4,
            "mismatched input ',' expecting {'+', '-', '*', '/', '%', POWER",
        ),
        ("if(1;)2", 4, "extraneous input ';' expecting ')'"),
        ("sin(1,", 6, "mismatched input '<EOF>' expecting"),
        ("a=;\n", 2, "mismatched input ';' expecting"),
    ] {
        let error = Expression::compile(source, &[]).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Parser, "{source}");
        assert_eq!(error.position, column, "{source}");
        assert!(error.message.contains(detail), "{source}: {error}");
    }
}

#[test]
fn query_sees_current_slots_and_failure_stops_execution() {
    struct Callback;
    impl runtime::Queries for Callback {
        fn lookup(
            &mut self,
            space: QuerySpace,
            point: [f64; 3],
            slots: &mut Locals,
        ) -> Result<(i32, i32)> {
            assert_eq!(space, QuerySpace::Relative);
            assert_eq!(point, [1., 2., 3.]);
            let x = slots.ids["x"];
            assert_eq!(slots.read(x, -1)?, 7.);
            slots.set(x, 11.);
            Err(ExpressionError::evaluation(-1, "Query failed"))
        }
    }
    let mut p = Expression::compile("x=7; queryRel(1,2,3,-1,-1); x=0", &[]).unwrap();
    let result = runtime::execute(
        &p.code,
        &p.statements,
        &mut p.slots,
        Callback,
        Instant::now() + Duration::from_secs(1),
    );
    assert_eq!(result, Err(ExpressionError::evaluation(-1, "Query failed")));
    assert_eq!(p.slot_value("x"), Some(11.));
}

#[test]
fn query_matches_the_final_value_of_variable_arguments() {
    // The fifth argument can mutate the fourth. Only identifiers are live
    // references, while unary plus and arithmetic produce constant values.
    check("a=1;query(2,2,0,a,++a)", 1.);
    check("a=1;query(2,2,0,(a),++a)", 1.);
    check("a=1;query(1,2,0,+a,++a);a", 2.);
    check("a=1;query(1,2,0,a+0,++a)", 1.);

    struct ChangeDuringLookup;
    impl runtime::Queries for ChangeDuringLookup {
        fn lookup(&mut self, _: QuerySpace, _: [f64; 3], slots: &mut Locals) -> Result<(i32, i32)> {
            slots.set(slots.ids["kind"], 3.);
            slots.set(slots.ids["data"], -1.);
            Ok((3, 4))
        }
    }
    let mut p = Expression::compile("kind=1; data=2; query(0,0,0,kind,data)", &[]).unwrap();
    let result = runtime::execute(
        &p.code,
        &p.statements,
        &mut p.slots,
        ChangeDuringLookup,
        Instant::now() + Duration::from_secs(1),
    );
    assert_eq!(result, Ok(1.));
    assert_eq!(p.slot_value("data"), Some(4.));
}
