// Keep these slots disjoint from those in wie-wipi-c/src/globals.rs.
pub const SUPPORT_CONTEXT_BASE: u32 = 0x7fff0000; // 4 bytes: active JavaSupportContext pointer.
pub const GRAPHICS_STATE_ROOT: u32 = 0x7fff1008; // 4 bytes: LgtGraphicsState pointer.
pub const DISPLAY_PROPERTIES_ROOT: u32 = 0x7fff1010; // 12 bytes: LgtDisplayProperties.
pub const CLET_FUNCTIONS: u32 = 0x7fff1074; // Registered CletFunctions record.
