//! This mod needs no event registration or JNI dispatch.
use fabric::{
    ModInitializer,
    statics::{
        StaticError, argb, block_pos, fluid_constants,
        layer_light_section_storage_section_state as light, mth, section_pos, string_util,
        vec_delta_codec,
    },
};

#[fabric::init]
pub struct StaticChecks;
impl ModInitializer for StaticChecks {
    fn on_initialize() {
        let state = light::neighbor_count_bi(-32, 26).unwrap();
        assert_eq!(state, -6);
        assert_eq!(light::neighbor_count(state), Ok(26));
        assert_eq!(
            light::neighbor_count_bi(state, 27),
            Err(StaticError::InvalidBounds)
        );
        assert_eq!(fluid_constants::from_bucket_fraction(1, 3), Ok(27_000));
        assert_eq!(
            fluid_constants::from_bucket_fraction(1, 7),
            Err(StaticError::InvalidBounds)
        );
        assert_eq!(
            fluid_constants::from_bucket_fraction(0, 0),
            Err(StaticError::DivisionByZero)
        );
        assert_eq!(argb::red(0x12345678), Ok(0x34));
        assert_eq!(mth::floor_div(-23, 5), Ok(-5));
        assert_eq!(mth::floor_div(i32::MIN, -1), Ok(i32::MIN));
        assert_eq!(mth::floor_div(1, 0), Err(StaticError::DivisionByZero));
        assert_eq!(mth::square_i32(i32::MAX), Ok(1));
        assert_eq!(
            mth::smallest_square_side(-1),
            Err(StaticError::InvalidBounds)
        );
        assert_eq!(mth::smallest_square_side(17), Ok(5));
        assert_eq!(mth::smallest_square_side(i32::MAX), Ok(46_341));
        assert_eq!(mth::ceillog2(17), Ok(5));
        assert_eq!(mth::ceillog2(i32::MAX), Ok(31));
        assert_eq!(mth::log2(0), Ok(-1));
        assert_eq!(mth::log2(i32::MIN), Ok(31));
        assert_eq!(mth::lerp_f32(0.25, -8., 8.), Ok(-4.));
        assert_eq!(section_pos::block_to_section_coord_i32(-17), Ok(-2));
        let packed = block_pos::as_long(33_554_431, 2047, -33_554_432).unwrap();
        let shifted = block_pos::offset(packed, 1, 1, -1).unwrap();
        assert_eq!(block_pos::get_x(shifted), Ok(-33_554_432));
        assert_eq!(block_pos::get_y(shifted), Ok(-2048));
        assert_eq!(block_pos::get_z(shifted), Ok(33_554_431));
        assert_eq!(section_pos::block_to_section(-1), Ok(-1));
        let half_step = 0.5 / 4096.;
        assert_eq!(
            vec_delta_codec::encoding_precision_loss(half_step),
            Ok(half_step)
        );
        assert_eq!(
            vec_delta_codec::encoding_precision_loss(-half_step),
            Ok(half_step)
        );
        assert_eq!(string_util::is_whitespace(0x00a0), Ok(true));
        assert_eq!(string_util::is_whitespace(0x0085), Ok(false));
        println!("RUST_FABRIC_STATICS_OK");
    }
}
