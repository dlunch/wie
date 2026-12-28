use wie_core_arm::SvcId;

#[derive(Copy, Clone)]
#[repr(u32)]
pub enum InitSvcId {
    GetInterface = 0,
    JavaThrow = 1,
    JavaIsInstance = 2,
    JavaNew = 3,
    JavaArrayNew = 4,
    JavaClassLoad = 5,
    Alloc = 6,
    VisitGcRoot = 7,
    JavaThrowInstance = 8,
}

impl TryFrom<SvcId> for InitSvcId {
    type Error = wie_util::WieError;

    fn try_from(value: SvcId) -> Result<Self, Self::Error> {
        Ok(match value.0 {
            0 => Self::GetInterface,
            1 => Self::JavaThrow,
            2 => Self::JavaIsInstance,
            3 => Self::JavaNew,
            4 => Self::JavaArrayNew,
            5 => Self::JavaClassLoad,
            6 => Self::Alloc,
            7 => Self::VisitGcRoot,
            8 => Self::JavaThrowInstance,
            _ => return Err(wie_util::WieError::FatalError(alloc::format!("Unknown KTF init SVC id {}", value.0))),
        })
    }
}

impl From<InitSvcId> for u32 {
    fn from(value: InitSvcId) -> Self {
        value as u32
    }
}

#[derive(Copy, Clone)]
#[repr(u32)]
pub enum JavaSvcId {
    JavaJump1 = 7,
    JavaJump2 = 8,
    JavaJump3 = 9,
    GetJavaMethod = 10,
    GetField = 11,
    Safepoint = 12,
    StackOverflow = 13,
    MonitorEnter = 14,
    MonitorExit = 15,
    RegisterClass = 16,
    RegisterJavaString = 17,
    CallNative = 18,
}

impl TryFrom<SvcId> for JavaSvcId {
    type Error = wie_util::WieError;

    fn try_from(value: SvcId) -> Result<Self, Self::Error> {
        Ok(match value.0 {
            7 => Self::JavaJump1,
            8 => Self::JavaJump2,
            9 => Self::JavaJump3,
            10 => Self::GetJavaMethod,
            11 => Self::GetField,
            12 => Self::Safepoint,
            13 => Self::StackOverflow,
            14 => Self::MonitorEnter,
            15 => Self::MonitorExit,
            16 => Self::RegisterClass,
            17 => Self::RegisterJavaString,
            18 => Self::CallNative,
            _ => return Err(wie_util::WieError::FatalError(alloc::format!("Unknown KTF Java SVC id {}", value.0))),
        })
    }
}

impl From<JavaSvcId> for u32 {
    fn from(value: JavaSvcId) -> Self {
        value as u32
    }
}

#[derive(Copy, Clone)]
#[repr(u32)]
pub enum MnSvcId {
    GetInterface = 0,
    Throw = 1,
    ThrowInstance = 2,
    New = 3,
    NewArray = 4,
    LoadClass = 5,
    GetClass = 6,
    IsInstance = 7,
    GetField = 8,
    InitializeClass = 9,
    GetMethod = 10,
    GetArrayClass = 11,
    NewPrimitiveArray = 12,
    NewMultiArray = 13,
    Call = 14,
    MonitorEnter = 15,
    MonitorExit = 16,
    Safepoint = 17,
    CallNative = 18,
    StringToCString = 19,
}

impl TryFrom<SvcId> for MnSvcId {
    type Error = wie_util::WieError;

    fn try_from(value: SvcId) -> Result<Self, Self::Error> {
        Ok(match value.0 {
            0 => Self::GetInterface,
            1 => Self::Throw,
            2 => Self::ThrowInstance,
            3 => Self::New,
            4 => Self::NewArray,
            5 => Self::LoadClass,
            6 => Self::GetClass,
            7 => Self::IsInstance,
            8 => Self::GetField,
            9 => Self::InitializeClass,
            10 => Self::GetMethod,
            11 => Self::GetArrayClass,
            12 => Self::NewPrimitiveArray,
            13 => Self::NewMultiArray,
            14 => Self::Call,
            15 => Self::MonitorEnter,
            16 => Self::MonitorExit,
            17 => Self::Safepoint,
            18 => Self::CallNative,
            19 => Self::StringToCString,
            _ => return Err(wie_util::WieError::FatalError(alloc::format!("Unknown KTF MN SVC id {}", value.0))),
        })
    }
}

impl From<MnSvcId> for u32 {
    fn from(value: MnSvcId) -> Self {
        value as u32
    }
}

#[derive(Copy, Clone)]
#[repr(u16)]
pub enum WIPICKernelMethodId {
    Printk = 0,
    Sprintk = 1,
    GetExecNames = 2,
    Execute = 3,
    Mexecute = 4,
    Load = 5,
    Mload = 6,
    Exit = 7,
    ProgramStop = 8,
    GetCurProgramId = 9,
    GetParentProgramId = 10,
    GetAppManagerId = 11,
    GetProgramInfo = 12,
    GetAccessLevel = 13,
    GetProgramName = 14,
    CreateSharedBuf = 15,
    DestroySharedBuf = 16,
    GetSharedBuf = 17,
    GetSharedBufSize = 18,
    ResizeSharedBuf = 19,
    Alloc = 20,
    Calloc = 21,
    Free = 22,
    GetTotalMemory = 23,
    GetFreeMemory = 24,
    DefTimer = 25,
    SetTimer = 26,
    UnsetTimer = 27,
    CurrentTime = 28,
    GetSystemProperty = 29,
    SetSystemProperty = 30,
    GetResourceId = 31,
    GetResource = 32,
    Reserved1 = 33,
    Reserved2 = 34,
    Reserved3 = 35,
    Reserved4 = 36,
    Reserved5 = 37,
    Reserved6 = 38,
    Reserved7 = 39,
    Reserved8 = 40,
    Reserved9 = 41,
    Reserved10 = 42,
    Reserved11 = 43,
    SendMessage = 44,
    SetTimerEx = 45,
    GetSystemState = 46,
    CreateSystemProgressBar = 47,
    SetSystemProgressBar = 48,
    DestroySystemProgressBar = 49,
    ExecuteEx = 50,
    GetProcAddress = 51,
    Unload = 52,
    CreateSysMessageBox = 53,
    DestroySysMessageBox = 54,
    GetProgramIdList = 55,
    GetProgramInfo2 = 56,
    Reserved12 = 57,
    Reserved13 = 58,
    CreateAppPrivateArea = 59,
    GetAppPrivateArea = 60,
    CreateLibPrivateArea = 61,
    GetLibPrivateArea = 62,
    GetPlatformVersion = 63,
    GetToken = 64,
}

impl From<WIPICKernelMethodId> for u16 {
    fn from(value: WIPICKernelMethodId) -> Self {
        value as u16
    }
}

impl TryFrom<u16> for WIPICKernelMethodId {
    type Error = wie_util::WieError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Ok(match value {
            0 => Self::Printk,
            1 => Self::Sprintk,
            2 => Self::GetExecNames,
            3 => Self::Execute,
            4 => Self::Mexecute,
            5 => Self::Load,
            6 => Self::Mload,
            7 => Self::Exit,
            8 => Self::ProgramStop,
            9 => Self::GetCurProgramId,
            10 => Self::GetParentProgramId,
            11 => Self::GetAppManagerId,
            12 => Self::GetProgramInfo,
            13 => Self::GetAccessLevel,
            14 => Self::GetProgramName,
            15 => Self::CreateSharedBuf,
            16 => Self::DestroySharedBuf,
            17 => Self::GetSharedBuf,
            18 => Self::GetSharedBufSize,
            19 => Self::ResizeSharedBuf,
            20 => Self::Alloc,
            21 => Self::Calloc,
            22 => Self::Free,
            23 => Self::GetTotalMemory,
            24 => Self::GetFreeMemory,
            25 => Self::DefTimer,
            26 => Self::SetTimer,
            27 => Self::UnsetTimer,
            28 => Self::CurrentTime,
            29 => Self::GetSystemProperty,
            30 => Self::SetSystemProperty,
            31 => Self::GetResourceId,
            32 => Self::GetResource,
            33 => Self::Reserved1,
            34 => Self::Reserved2,
            35 => Self::Reserved3,
            36 => Self::Reserved4,
            37 => Self::Reserved5,
            38 => Self::Reserved6,
            39 => Self::Reserved7,
            40 => Self::Reserved8,
            41 => Self::Reserved9,
            42 => Self::Reserved10,
            43 => Self::Reserved11,
            44 => Self::SendMessage,
            45 => Self::SetTimerEx,
            46 => Self::GetSystemState,
            47 => Self::CreateSystemProgressBar,
            48 => Self::SetSystemProgressBar,
            49 => Self::DestroySystemProgressBar,
            50 => Self::ExecuteEx,
            51 => Self::GetProcAddress,
            52 => Self::Unload,
            53 => Self::CreateSysMessageBox,
            54 => Self::DestroySysMessageBox,
            55 => Self::GetProgramIdList,
            56 => Self::GetProgramInfo2,
            57 => Self::Reserved12,
            58 => Self::Reserved13,
            59 => Self::CreateAppPrivateArea,
            60 => Self::GetAppPrivateArea,
            61 => Self::CreateLibPrivateArea,
            62 => Self::GetLibPrivateArea,
            63 => Self::GetPlatformVersion,
            64 => Self::GetToken,
            _ => {
                return Err(wie_util::WieError::FatalError(alloc::format!(
                    "Unknown KTF WIPIC kernel method id {value}"
                )));
            }
        })
    }
}

#[derive(Copy, Clone)]
#[repr(u16)]
pub enum WIPICGraphicsMethodId {
    GetImageProperty = 0,
    GetImageFramebuffer = 1,
    GetScreenFramebuffer = 2,
    DestroyOffscreenFramebuffer = 3,
    CreateOffscreenFramebuffer = 4,
    InitContext = 5,
    SetContext = 6,
    GetContext = 7,
    PutPixel = 8,
    DrawLine = 9,
    DrawRect = 10,
    FillRect = 11,
    CopyFrameBuffer = 12,
    DrawImage = 13,
    CopyArea = 14,
    DrawArc = 15,
    FillArc = 16,
    DrawString = 17,
    DrawUnicodeString = 18,
    GetRgbPixels = 19,
    SetRgbPixels = 20,
    FlushLcd = 21,
    GetPixelFromRgb = 22,
    GetRgbFromPixel = 23,
    GetDisplayInfo = 24,
    Repaint = 25,
    GetFont = 26,
    GetFontHeight = 27,
    GetFontAscent = 28,
    GetFontDescent = 29,
    GetStringWidth = 30,
    GetUnicodeStringWidth = 31,
    CreateImage = 32,
    DestroyImage = 33,
    DecodeNextImage = 34,
    EncodeImage = 35,
    PostEvent = 36,
    HandleInput = 37,
    SetCurrentMode = 38,
    GetCurrentMode = 39,
    GetSupportModeCount = 40,
    GetSupportedModes = 41,
    FillPolygon = 42,
    DrawPolygon = 43,
    ShowAnnunciator = 44,
    GetAnnunciatorInfo = 45,
    SetAnnunciatorIcon = 46,
    GetIdleHelpLineInfo = 47,
    ShowHelpLine = 48,
    GetCharGlyph = 49,
    CreateImageEx = 50,
    HideHelpLine = 51,
    SetCloneScreenFramebuffer = 52,
    GetFontEx = 53,
    GetFontLists = 54,
    GetFontInfo = 55,
    SetFontHelpLine = 56,
    GetFontHelpLine = 57,
    EncodeImageEx = 58,
    GetImageInfo = 59,
}

impl From<WIPICGraphicsMethodId> for u16 {
    fn from(value: WIPICGraphicsMethodId) -> Self {
        value as u16
    }
}

impl TryFrom<u16> for WIPICGraphicsMethodId {
    type Error = wie_util::WieError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Ok(match value {
            0 => Self::GetImageProperty,
            1 => Self::GetImageFramebuffer,
            2 => Self::GetScreenFramebuffer,
            3 => Self::DestroyOffscreenFramebuffer,
            4 => Self::CreateOffscreenFramebuffer,
            5 => Self::InitContext,
            6 => Self::SetContext,
            7 => Self::GetContext,
            8 => Self::PutPixel,
            9 => Self::DrawLine,
            10 => Self::DrawRect,
            11 => Self::FillRect,
            12 => Self::CopyFrameBuffer,
            13 => Self::DrawImage,
            14 => Self::CopyArea,
            15 => Self::DrawArc,
            16 => Self::FillArc,
            17 => Self::DrawString,
            18 => Self::DrawUnicodeString,
            19 => Self::GetRgbPixels,
            20 => Self::SetRgbPixels,
            21 => Self::FlushLcd,
            22 => Self::GetPixelFromRgb,
            23 => Self::GetRgbFromPixel,
            24 => Self::GetDisplayInfo,
            25 => Self::Repaint,
            26 => Self::GetFont,
            27 => Self::GetFontHeight,
            28 => Self::GetFontAscent,
            29 => Self::GetFontDescent,
            30 => Self::GetStringWidth,
            31 => Self::GetUnicodeStringWidth,
            32 => Self::CreateImage,
            33 => Self::DestroyImage,
            34 => Self::DecodeNextImage,
            35 => Self::EncodeImage,
            36 => Self::PostEvent,
            37 => Self::HandleInput,
            38 => Self::SetCurrentMode,
            39 => Self::GetCurrentMode,
            40 => Self::GetSupportModeCount,
            41 => Self::GetSupportedModes,
            42 => Self::FillPolygon,
            43 => Self::DrawPolygon,
            44 => Self::ShowAnnunciator,
            45 => Self::GetAnnunciatorInfo,
            46 => Self::SetAnnunciatorIcon,
            47 => Self::GetIdleHelpLineInfo,
            48 => Self::ShowHelpLine,
            49 => Self::GetCharGlyph,
            50 => Self::CreateImageEx,
            51 => Self::HideHelpLine,
            52 => Self::SetCloneScreenFramebuffer,
            53 => Self::GetFontEx,
            54 => Self::GetFontLists,
            55 => Self::GetFontInfo,
            56 => Self::SetFontHelpLine,
            57 => Self::GetFontHelpLine,
            58 => Self::EncodeImageEx,
            59 => Self::GetImageInfo,
            _ => {
                return Err(wie_util::WieError::FatalError(alloc::format!(
                    "Unknown KTF WIPIC graphics method id {value}"
                )));
            }
        })
    }
}

#[derive(Copy, Clone)]
#[repr(u16)]
pub enum WIPICFsMethodId {
    Open = 0,
    Read = 1,
    Write = 2,
    Close = 3,
    Seek = 4,
    FileAttribute = 5,
    Remove = 6,
    Rename = 7,
    MkDir = 8,
    RmDir = 9,
    List = 10,
    TotalSpace = 11,
    Available = 12,
    SetMode = 13,
    GetCounts = 14,
    Tell = 15,
    Exists = 16,
}

impl From<WIPICFsMethodId> for u16 {
    fn from(value: WIPICFsMethodId) -> Self {
        value as u16
    }
}

impl TryFrom<u16> for WIPICFsMethodId {
    type Error = wie_util::WieError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Ok(match value {
            0 => Self::Open,
            1 => Self::Read,
            2 => Self::Write,
            3 => Self::Close,
            4 => Self::Seek,
            5 => Self::FileAttribute,
            6 => Self::Remove,
            7 => Self::Rename,
            8 => Self::MkDir,
            9 => Self::RmDir,
            10 => Self::List,
            11 => Self::TotalSpace,
            12 => Self::Available,
            13 => Self::SetMode,
            14 => Self::GetCounts,
            15 => Self::Tell,
            16 => Self::Exists,
            _ => {
                return Err(wie_util::WieError::FatalError(alloc::format!(
                    "Unknown KTF WIPIC filesystem method id {value}"
                )));
            }
        })
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
#[repr(u32)]
pub enum WIPICTableId {
    Kernel = 0,
    Util = 1,
    Misc = 2,
    Graphics = 3,
    Interface3 = 4,
    Database = 5,
    Interface5 = 6,
    Fs = 7,
    Interface7 = 8,
    Uic = 9,
    Media = 10,
    Net = 11,
    Interface11 = 12,
    Interface12 = 13,
    Interface13 = 14,
    Interface14 = 15,
    Interface15 = 16,
    Interface16 = 17,
    UserMemory = 18,
    Mn = 19,
    Micro3D = 20,
}

impl WIPICTableId {
    pub fn function_id(self, method_id: impl Into<u16>) -> u32 {
        ((self as u32) << 16) | method_id.into() as u32
    }
}

impl TryFrom<u32> for WIPICTableId {
    type Error = wie_util::WieError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Ok(match value {
            0 => Self::Kernel,
            1 => Self::Util,
            2 => Self::Misc,
            3 => Self::Graphics,
            4 => Self::Interface3,
            5 => Self::Database,
            6 => Self::Interface5,
            7 => Self::Fs,
            8 => Self::Interface7,
            9 => Self::Uic,
            10 => Self::Media,
            11 => Self::Net,
            12 => Self::Interface11,
            13 => Self::Interface12,
            14 => Self::Interface13,
            15 => Self::Interface14,
            16 => Self::Interface15,
            17 => Self::Interface16,
            18 => Self::UserMemory,
            19 => Self::Mn,
            20 => Self::Micro3D,
            _ => return Err(wie_util::WieError::FatalError(alloc::format!("Unknown KTF WIPIC table id {value}"))),
        })
    }
}
