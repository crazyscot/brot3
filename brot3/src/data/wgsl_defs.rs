//! WGSL definitions export

use std::{fmt::Write, sync::LazyLock};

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

/// The complete collection of WGSL definitions exported by this module
pub static ALL: LazyLock<String> = LazyLock::new(|| {
    let mut s = String::new();
    wgsl_types!(s; push_wgsl_defs);
    wgsl_enums!(s; push_wgsl_enumdefs);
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
}
