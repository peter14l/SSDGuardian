pub mod classifier;
pub mod patterns;

pub use classifier::classify_process;
pub use patterns::{detect_patterns, detect_patterns_with_profile, generate_recommendations};
