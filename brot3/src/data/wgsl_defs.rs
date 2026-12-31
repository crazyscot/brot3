//! WGSL definitions export

use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    fmt::Write,
    sync::LazyLock,
};

use crate::{ESCAPE_THRESHOLD, ESCAPE_THRESHOLD_LOGLOG2, ESCAPE_THRESHOLD_SQ};

#[allow(clippy::wildcard_imports)]
use super::*;

macro_rules! wgsl_types {
    ($s:ident; $m:ident) => {
        $m!(
            $s;
            Size,
            WgslVec2,
            PushExponent,
            Palette,
            WgslFlags,
            FragmentConstants,
            PointResult,
            ReferencePoint,
        );
    };
}

macro_rules! wgsl_enums {
    ($s:ident; $m:ident) => {
        $m!(
            $s;
            Algorithm,
            BoundaryClass,
            Colourer,
            Modifier,
            NumericType,
        );
    };
}

macro_rules! push_wgsl_defs {
    ($s:ident; $($ty:ty),+ $(,)?) => {
        $(
            $s.push_str(<$ty as my_wgsl::WgslCompatible>::WGSL_DEFINE);
            $s.push('\n');
        )+
    };
}

macro_rules! push_wgsl_enumdefs {
    ($s:ident; $($ty:ty),+ $(,)?) => {
        $(
            $s.push_str(<$ty>::WGSL_DEFINE);
            $s.push('\n');
        )+
    };
}

macro_rules! push_wgsl_constants {
    ($s:ident; $($name:ident),+ $(,)?) => {
        $(
            writeln!($s, "const {}: f32 = {:?};", stringify!($name), $name)
                .expect("writing to a String cannot fail");
        )+
    };
}

/// The complete collection of WGSL definitions exported by this module
pub static ALL: LazyLock<String> = LazyLock::new(|| {
    let mut s = String::new();
    wgsl_types!(s; push_wgsl_defs);
    wgsl_enums!(s; push_wgsl_enumdefs);
    push_wgsl_constants!(
        s;
        ESCAPE_THRESHOLD,
        ESCAPE_THRESHOLD_SQ,
        ESCAPE_THRESHOLD_LOGLOG2,
        PI,
        TAU,
        FRAC_PI_2,
    );
    for flag in <Flags as bitflags::Flags>::FLAGS {
        if flag.is_named() && flag.value().bits() < (1 << 28) {
            writeln!(
                s,
                "const FLAG_{}: u32 = {}u;",
                flag.name(),
                flag.value().bits()
            )
            .expect("writing to a String cannot fail");
        }
    }
    s
});

#[cfg(test)]
mod tests {
    #[test]
    fn wgsl_defines() {
        println!("{}", *super::ALL);
        assert!(super::ALL.contains("struct FragmentConstants"));
        assert!(super::ALL.contains("struct Palette"));
        assert!(super::ALL.contains("struct PushExponent"));
        assert!(super::ALL.contains("Algorithm_Mandelbrot"));
        assert!(super::ALL.contains("BoundaryClass_VeryClose"));
        assert!(super::ALL.contains("Colourer_Mandy"));
        assert!(super::ALL.contains("Modifier_Filaments"));
        assert!(super::ALL.contains("NumericType_Integer"));
    }

    #[test]
    fn wgsl_defines_named_flags() {
        use super::Flags;

        let flags = <Flags as bitflags::Flags>::FLAGS;
        for flag in flags
            .iter()
            .filter(|flag| flag.is_named() && flag.value().bits() < (1 << 28))
        {
            let definition = format!(
                "const FLAG_{}: u32 = {}u;",
                flag.name(),
                flag.value().bits()
            );
            assert_eq!(super::ALL.matches(&definition).count(), 1);
        }
        assert_eq!(
            super::ALL
                .lines()
                .filter(|line| line.starts_with("const FLAG_"))
                .count(),
            flags
                .iter()
                .filter(|flag| flag.is_named() && flag.value().bits() < (1 << 28))
                .count()
        );
    }

    #[test]
    fn wgsl_constants_match_rust() {
        for (name, expected) in [
            ("ESCAPE_THRESHOLD", crate::ESCAPE_THRESHOLD),
            ("ESCAPE_THRESHOLD_SQ", crate::ESCAPE_THRESHOLD_SQ),
            ("ESCAPE_THRESHOLD_LOGLOG2", crate::ESCAPE_THRESHOLD_LOGLOG2),
            ("PI", std::f32::consts::PI),
            ("TAU", std::f32::consts::TAU),
            ("FRAC_PI_2", std::f32::consts::FRAC_PI_2),
        ] {
            let prefix = format!("const {name}: f32 = ");
            let mut values = super::ALL
                .lines()
                .filter_map(|line| line.strip_prefix(&prefix));
            let value: f32 = values
                .next()
                .unwrap()
                .strip_suffix(';')
                .unwrap()
                .parse()
                .unwrap();
            assert_eq!(value.to_bits(), expected.to_bits(), "{name}");
            assert!(values.next().is_none(), "{name} defined more than once");
        }
        assert!(
            (crate::ESCAPE_THRESHOLD_LOGLOG2 - crate::ESCAPE_THRESHOLD.log2().log2()).abs()
                <= f32::EPSILON
        );
    }
}
