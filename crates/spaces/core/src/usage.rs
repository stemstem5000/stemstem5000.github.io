//! How much room the data repository takes on GitHub, and how much there is.

use crate::lang::{Lang, lang, tr};

const KB: f64 = 1024.0;

/// The size of a repository GitHub recommends staying below, history included
/// (docs.github.com, «Repository limits»).
pub const RECOMMENDED_MAX: f64 = 10.0 * KB * KB * KB;

fn decimal(number: String) -> String {
    if lang() == Lang::German { number.replace('.', ",") } else { number }
}

/// «850 KB», «11,0 MB», «1,25 GB».
pub fn format_size(bytes: f64) -> String {
    let (value, decimals, unit) = if bytes < KB * KB {
        (bytes / KB, 0, "KB")
    } else if bytes < KB * KB * KB {
        (bytes / (KB * KB), 1, "MB")
    } else {
        (bytes / (KB * KB * KB), 2, "GB")
    };
    decimal(format!("{value:.decimals$} {unit}"))
}

/// The share of [`RECOMMENDED_MAX`]: «0,1 %», «unter 0,1 %».
pub fn format_share(bytes: f64) -> String {
    let percent = bytes / RECOMMENDED_MAX * 100.0;
    if percent < 0.1 { tr("unter 0,1 %", "under 0.1 %").to_owned() } else { decimal(format!("{percent:.1} %")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_have_a_fitting_unit() {
        assert_eq!(format_size(850.0 * KB), "850 KB");
        assert_eq!(format_size(11_228.0 * KB), "11,0 MB");
        assert_eq!(format_size(1.25 * KB * KB * KB), "1,25 GB");
        assert_eq!(format_size(RECOMMENDED_MAX), "10,00 GB");
    }

    #[test]
    fn the_share_is_of_what_github_recommends() {
        assert_eq!(format_share(0.0), "unter 0,1 %");
        assert_eq!(format_share(11_228.0 * KB), "0,1 %");
        assert_eq!(format_share(RECOMMENDED_MAX / 4.0), "25,0 %");
    }
}
