//! This mod needs no event registration or JNI dispatch.
use fabric::{
    ModInitializer,
    statics::{StaticError, argb, mth, section_pos},
};

#[fabric::init]
pub struct StaticChecks;
impl ModInitializer for StaticChecks {
    fn on_initialize() {
        assert_eq!(argb::red(0x12345678), Ok(0x34));
        assert_eq!(mth::floor_div(-23, 5), Ok(-5));
        assert_eq!(mth::floor_div(i32::MIN, -1), Ok(i32::MIN));
        assert_eq!(mth::floor_div(1, 0), Err(StaticError::DivisionByZero));
        assert_eq!(mth::square_i32(i32::MAX), Ok(1));
        assert_eq!(mth::lerp_f32(0.25, -8., 8.), Ok(-4.));
        assert_eq!(section_pos::block_to_section_coord_i32(-17), Ok(-2));
        println!("RUST_FABRIC_STATICS_OK");
    }
}
