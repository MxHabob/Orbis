pub mod gateway;
pub mod google;
pub mod microsoft;

pub use gateway::IdentityGatewayAdapter;
pub use google::GoogleIdentityAdapter;
pub use microsoft::MicrosoftIdentityAdapter;
