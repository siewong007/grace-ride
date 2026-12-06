//! Bilingual error messages (中文 / English) matched exhaustively over `ErrorKey`.
//!
//! Both languages live side-by-side in `render` with zero shadow sub-enums.

use crate::i18n::{keys::ErrorKey, Lang};

pub fn pair(lang: Lang, zh: &'static str, en: &'static str) -> String {
    crate::i18n::t(lang, zh, en).to_string()
}

pub fn render(lang: Lang, key: &ErrorKey) -> String {
    match key {
        // --- common ---
        ErrorKey::NotFound => pair(lang, "找不到资料", "Not found"),
        ErrorKey::Unauthorized => pair(lang, "请先登入", "Please log in first"),
        ErrorKey::Forbidden => pair(lang, "无权限", "No permission"),
        ErrorKey::ServerError => pair(
            lang,
            "系统错误，请稍后再试",
            "Something went wrong, please try again later",
        ),
        ErrorKey::InvalidAction => pair(lang, "操作无效", "Invalid action"),
        ErrorKey::InvalidStatus => pair(lang, "状态无效", "Invalid status"),
        ErrorKey::InvalidDate => pair(lang, "日期格式不正确", "Invalid date format"),
        ErrorKey::NoPermission => pair(
            lang,
            "您没有权限执行此操作",
            "You do not have permission to do this",
        ),
        ErrorKey::MfaRequired => pair(
            lang,
            "此功能需要通行密钥或双重验证（2FA）登入",
            "This feature requires a passkey or two-factor (2FA) login",
        ),
        ErrorKey::RateLimited => pair(
            lang,
            "请求过于频繁，请稍后再试",
            "Too many requests; please try again later",
        ),
        ErrorKey::FeatureDisabled => pair(
            lang,
            "此功能目前已停用",
            "This feature is currently disabled",
        ),
        // --- admin ---
        ErrorKey::CannotDisableSelf => pair(
            lang,
            "不能停用自己或移除自己管理角色的权限",
            "You cannot disable yourself or remove your own right to manage roles",
        ),
        ErrorKey::CannotGrantSelfFinance => pair(
            lang,
            "不能自行授予财务权限，请由另一位管理员操作",
            "You cannot grant yourself finance permissions; another admin must do it",
        ),
        ErrorKey::SecondAdminRequired => pair(
            lang,
            "恢复管理职务账号需要另一位管理员确认",
            "Recovering a privileged account requires a second, different admin to confirm",
        ),
        ErrorKey::CannotDeleteAllMembersGroup => pair(
            lang,
            "不能删除“全体会员”群体",
            "The \"All members\" group cannot be deleted",
        ),
        ErrorKey::GroupNameRequired => pair(lang, "请填写群体名称", "Please enter a group name"),
        ErrorKey::GroupNameExists => {
            pair(lang, "群体名称已存在", "This group name already exists")
        },
        ErrorKey::AreaNameRequired => pair(lang, "请填写地区名称", "Please enter an area name"),
        ErrorKey::AreaExists => pair(lang, "地区已存在", "This area already exists"),
        ErrorKey::AreaPhotoLimit => pair(
            lang,
            "每个地区最多 10 张照片，请先删除一张",
            "An area can have up to 10 photos; remove one first",
        ),
        ErrorKey::AreaPhotoCaptionTooLong => pair(
            lang,
            "照片说明不能超过 120 个字",
            "A photo caption can be up to 120 characters",
        ),
        ErrorKey::RequestAlreadyHandled => pair(
            lang,
            "此申请已处理",
            "This request has already been handled",
        ),
        ErrorKey::EmailInvalid => pair(lang, "电邮格式不正确", "Invalid email address"),
        ErrorKey::UnknownRole => pair(
            lang,
            "所选角色已不存在，请刷新后重试",
            "A selected role no longer exists; please reload and try again",
        ),
        ErrorKey::RoleNameRequired => pair(
            lang,
            "请填写角色名称（最多 40 个字）",
            "Please enter a role name (up to 40 characters)",
        ),
        ErrorKey::RoleNameExists => pair(lang, "角色名称已存在", "This role name already exists"),
        ErrorKey::InvalidPermission => pair(
            lang,
            "权限项目无效，请刷新后重试",
            "Unknown permission; please reload and try again",
        ),
        ErrorKey::RolePermissionLocked => pair(
            lang,
            "超级管理员角色固定拥有全部权限，不能修改",
            "The super admin role always holds every permission and cannot be changed",
        ),
        ErrorKey::SystemRoleCannotBeDeleted => pair(
            lang,
            "内置角色不能删除，可改为调整其权限",
            "Built-in roles cannot be deleted; change their permissions instead",
        ),
        ErrorKey::CannotRemoveOwnRoleAccess => pair(
            lang,
            "不能移除自己管理角色的权限",
            "You cannot remove your own right to manage roles",
        ),
        ErrorKey::SuperadminOnly => pair(
            lang,
            "只有超级管理员可以授予超级管理员角色或变更其账号",
            "Only a super admin can give the super admin role or change a super admin's account",
        ),
        ErrorKey::LastSuperadmin => pair(
            lang,
            "必须保留至少一位启用中的超级管理员",
            "There must always be one active super admin",
        ),
        ErrorKey::LastActiveAdmin => pair(
            lang,
            "不能停用最后一位活跃管理员账号，请先指派另一位管理员",
            "Cannot deactivate the last active admin account; assign another admin first",
        ),
        ErrorKey::AdminAppointmentRestricted => pair(
            lang,
            "只有超级管理员、会长或副会长可以委任或卸任管理员",
            "Only the super admin, President or Vice-President can appoint or demote an administrator",
        ),
        ErrorKey::RankTooLow => pair(
            lang,
            "只能管理职级低于自己的成员和角色",
            "You can only manage members and roles ranked below you",
        ),
        ErrorKey::CannotGrantUnheldPermission => pair(
            lang,
            "不能授予自己不具备的权限",
            "You can't grant a permission you don't hold yourself",
        ),
        ErrorKey::AppointNextLevelOnly => pair(
            lang,
            "只能委任比自己低一级的职务",
            "You can only appoint the level directly below your own",
        ),
        ErrorKey::PresidentAcknowledgementRequired => pair(
            lang,
            "副会长将普通会员升为管理员前，必须先取得会长确认并勾选确认",
            "A Vice-President must confirm the President has acknowledged the appointment before making an ordinary member an administrator",
        ),
        ErrorKey::SettingsSuperadminOnly => pair(
            lang,
            "只有超级管理员可以授予系统设置权限",
            "Only the super admin can grant system settings access",
        ),
        ErrorKey::FareBatchEmpty => pair(
            lang,
            "请至少提供一条车费记录",
            "Provide at least one fare entry",
        ),
        ErrorKey::FareBatchTooLarge => pair(
            lang,
            "单次最多导入 10,000 条车费记录",
            "At most 10,000 fare entries can be imported at once",
        ),
        ErrorKey::FareUnknownArea => pair(
            lang,
            "导入包含未知地区，请先新增地区或勾选自动创建",
            "Some areas in the import do not exist; add them first or allow creating missing areas",
        ),
        ErrorKey::FareDuplicateConflict => pair(
            lang,
            "同一路线在导入文件中存在不同的车费金额",
            "The same route appears with conflicting fare amounts",
        ),
        // --- auth ---
        ErrorKey::InvalidCredentials => {
            pair(lang, "电邮或密码不正确", "Incorrect email or password")
        },
        ErrorKey::VerificationExpired => pair(
            lang,
            "验证已过期，请重试",
            "Verification expired; please try again",
        ),
        ErrorKey::InvalidCode => pair(lang, "验证码不正确", "Incorrect verification code"),
        ErrorKey::CodeAlreadyUsed => pair(
            lang,
            "此验证码已使用，请等待下一组数字",
            "This code has already been used; please wait for the next one",
        ),
        ErrorKey::Invalid2FaSecret => pair(lang, "2FA 密钥无效", "Invalid 2FA secret"),
        ErrorKey::TwoFactorAlreadyEnabled => pair(
            lang,
            "2FA 已开启。如需更换验证器，请通过管理员的账号恢复程序。",
            "2FA is already on. To change your authenticator, contact an admin for account recovery.",
        ),
        ErrorKey::TwoFactorNotConfigured => pair(
            lang,
            "尚未设置双重验证（2FA）",
            "Two-factor authentication (2FA) is not configured",
        ),
        ErrorKey::StartSetupFirst => pair(lang, "请先开始设置", "Please start setup first"),
        ErrorKey::PasswordTooShort => pair(
            lang,
            "密码至少需要 15 个字符（建议使用易于记忆的短语，允许空格，无需强制符号）",
            "Password must be at least 15 characters (a memorable passphrase with spaces works best; no symbol rules required)",
        ),
        ErrorKey::PasswordTooLong => pair(
            lang,
            "密码不能超过 1024 个字符",
            "Password cannot exceed 1024 characters",
        ),
        ErrorKey::PasswordCompromised => pair(
            lang,
            "此密码过于常见、重复或包含您的账号/应用信息，不符合 NIST 安全标准，请改用更独特的短语密码",
            "This password is too common, repetitive, or contains your account or app details. Please choose a more unique passphrase.",
        ),
        ErrorKey::PrivilegedIdleLockRequired => pair(
            lang,
            "管理人员账号须启用自动锁屏，且闲置锁定时间不可超过 60 分钟（NIST AAL2 安全要求）",
            "Staff accounts must keep idle screen lock enabled with a timeout of at most 60 minutes (NIST AAL2 requirement).",
        ),
        ErrorKey::CurrentPasswordIncorrect => {
            pair(lang, "目前密码不正确", "Current password is incorrect")
        },
        ErrorKey::InviteExpired => pair(
            lang,
            "邀请连结已失效，请联系管理员",
            "This invite link is no longer valid; contact an admin",
        ),
        ErrorKey::InviteAlreadyUsed => {
            pair(lang, "邀请连结已被使用", "This invite link has already been used")
        },
        ErrorKey::RecoveryLinkInvalid => pair(lang, "恢复连结无效", "Invalid recovery link"),
        ErrorKey::PasskeyFailed => pair(lang, "通行密钥验证失败", "Passkey verification failed"),
        ErrorKey::PasskeyRegistrationFailed(detail) => match lang {
            Lang::Zh => format!("通行密钥注册失败：{detail}"),
            Lang::En => format!("Passkey registration failed: {detail}"),
        },
        ErrorKey::BiometricFailed => pair(lang, "生物识别验证失败", "Biometric verification failed"),
        ErrorKey::BiometricRegistrationFailed => {
            pair(lang, "生物识别注册失败", "Biometric registration failed")
        },
        ErrorKey::ChallengeMismatch => pair(lang, "验证不匹配", "Challenge does not match"),
        ErrorKey::NameRequired => pair(lang, "请填写姓名", "Please enter your name"),
        ErrorKey::NameTooLong => pair(
            lang,
            "姓名不能超过 60 个字",
            "Name cannot exceed 60 characters",
        ),
        ErrorKey::PhoneInvalid => pair(
            lang,
            "电话号码需为 10 至 20 个字符",
            "Phone number must be 10 to 20 characters",
        ),
        ErrorKey::RecentSignInRequired => pair(
            lang,
            "为保护账号，请再次验证身份（使用通行密钥，或登出后重新登录），然后在 15 分钟内完成此设置。",
            "To protect your account, confirm it is you again (with your passkey, or by signing out and back in), then finish this within 15 minutes.",
        ),
        ErrorKey::EmailAlreadyRegistered => {
            pair(lang, "此电邮已经注册", "This email is already registered")
        },
        ErrorKey::TooManyFailedLogins => pair(
            lang,
            "登入失败次数过多，账号已暂时锁定 15 分钟。可改用通行密钥或 Google 登入。",
            "Too many failed logins; the account is locked for 15 minutes. You can sign in with a passkey or Google instead.",
        ),
        ErrorKey::TotpRequired => pair(
            lang,
            "请输入 6 位双重验证码或 8 位备用码以完成登入。",
            "Enter your 6-digit authenticator code or 8-character backup code to finish signing in.",
        ),
        ErrorKey::AuthDisabled => pair(
            lang,
            "此账号已停用，请联系管理员。",
            "This account is disabled. Please contact an admin.",
        ),
        ErrorKey::AccountPending => pair(
            lang,
            "账号尚未通过审核，目前只能使用个人资料。",
            "This account is waiting for approval. Only the profile is available.",
        ),
        ErrorKey::TermsRequired => pair(
            lang,
            "请先阅读并勾选同意使用条款。",
            "Please read the terms and opt in before continuing.",
        ),
        ErrorKey::SessionLocked => pair(
            lang,
            "屏幕已锁定，请验证后继续使用。",
            "Screen is locked. Verify your identity to continue.",
        ),
        ErrorKey::UnlockMethodRequired => pair(
            lang,
            "请提供通行密钥、双重验证码或备用码来解锁。",
            "Provide a passkey, two-factor code, or backup code to unlock.",
        ),
        ErrorKey::CannotDeleteLastSignInMethod => pair(
            lang,
            "请先设置密码或新增其他登入方式，再移除最后一个通行密钥/生物识别或 Google 连结。",
            "Set a password or add another sign-in method before removing your last remaining passkey, biometric, or Google link.",
        ),
        ErrorKey::TurnstileRequired => pair(
            lang,
            "请先完成人机验证再继续",
            "Please complete the human verification check before continuing",
        ),
        ErrorKey::TurnstileFailed => pair(
            lang,
            "人机验证失败或已过期，请重试",
            "Human verification failed or expired; please try again",
        ),
        ErrorKey::GoogleNotConfigured => pair(
            lang,
            "此服务器尚未开启 Google 登入功能。",
            "Google sign-in is not configured on this server.",
        ),
        ErrorKey::GoogleAuthCancelled => {
            pair(lang, "已取消 Google 验证。", "Google sign-in was cancelled.")
        },
        ErrorKey::GoogleAuthFailed => pair(
            lang,
            "Google 验证失败或已过期，请重试。",
            "Google verification failed or expired. Please try again.",
        ),
        ErrorKey::GoogleEmailUnverified => pair(
            lang,
            "您的 Google 账号电邮尚未通过 Google 验证。",
            "Your Google account email is not verified by Google.",
        ),
        ErrorKey::GoogleNotMember => pair(
            lang,
            "此 Google 账号不是恩典同行会员。请先向管理员索取邀请链接加入。",
            "This Google account is not registered as a Grace Ride member. Ask an admin for an invite link first.",
        ),
        ErrorKey::GoogleNotVerified => pair(
            lang,
            "此电邮已是会员，但尚未验证绑定 Google 账号。请先使用通行密钥或密码登入，并在「我的 → 账号安全」中完成 Google 账号验证。",
            "A member account exists for this email, but its Google account has not been verified yet. Sign in with your passkey or password and verify Google in Profile → Account Security.",
        ),
        ErrorKey::GoogleEmailMismatch => pair(
            lang,
            "所选的 Google 账号电邮与您注册的恩典同行电邮不一致。",
            "The selected Google account email does not match your registered Grace Ride email.",
        ),
        ErrorKey::GoogleAlreadyLinked => pair(
            lang,
            "此 Google 账号已绑定到另一位会员的账号。",
            "This Google account is already verified on another member account.",
        ),
        ErrorKey::PasswordResetInvalid => pair(
            lang,
            "密码重置验证无效或已过期，请重新通过 Google 验证。",
            "Password reset verification expired or is invalid. Verify with Google again to continue.",
        ),
        // --- events ---
        ErrorKey::EventNameRequired => {
            pair(lang, "请填写活动名称", "Please enter an event name")
        },
        ErrorKey::InvalidEventType => pair(lang, "活动类型无效", "Invalid event type"),
        ErrorKey::SelectVisibleGroup => pair(
            lang,
            "请至少选择一个可见群体",
            "Please select at least one visible group",
        ),
        ErrorKey::InvalidEventTime => pair(
            lang,
            "请填写正确的活动时间",
            "Please enter a valid event time",
        ),
        ErrorKey::InvalidSignupDeadline => pair(
            lang,
            "报名截止时间格式不正确",
            "Signup deadline format is invalid",
        ),
        ErrorKey::DeadlineAfterEvent => pair(
            lang,
            "报名截止不能晚于活动时间",
            "Signup deadline cannot be later than the event time",
        ),
        ErrorKey::EventNotOpen => pair(
            lang,
            "此活动不开放报名",
            "This event is not open for signup",
        ),
        ErrorKey::SignupClosed => pair(lang, "报名已截止", "Signup has closed"),
        ErrorKey::DriverRegistrationRequired => pair(
            lang,
            "需由交通组登记为志愿司机后才能提供接送",
            "You must be registered by the transport team as a volunteer driver to offer rides",
        ),
        ErrorKey::OnlyOrganiserCanCreate => pair(
            lang,
            "只有活动负责人可以发起活动",
            "Only event organisers can create events",
        ),
        ErrorKey::OnlyOrganiserCanEdit => pair(
            lang,
            "只有活动负责人可以修改",
            "Only the event organiser can edit",
        ),
        ErrorKey::OnlyOrganiserCanCancel => pair(
            lang,
            "只有活动负责人可以取消",
            "Only the event organiser can cancel",
        ),
        ErrorKey::OnlyOrganiserCanPerformAction => pair(
            lang,
            "只有活动负责人可以操作",
            "Only the event organiser can perform this action",
        ),
        ErrorKey::OnlyOrganiserCanViewSignups => pair(
            lang,
            "只有活动负责人可以查看报名名单",
            "Only the event organiser can view the signup list",
        ),
        ErrorKey::OnlyOrganiserCanRecordAttendance => pair(
            lang,
            "只有活动负责人可以记录出席",
            "Only the event organiser can record attendance",
        ),
        ErrorKey::AttendanceModuleDisabled => pair(
            lang,
            "此活动未开启出席签到模块",
            "The attendance module is not enabled for this event",
        ),
        ErrorKey::InvalidCheckinCode => pair(
            lang,
            "签到码无效或已更新",
            "The check-in code is invalid or has expired",
        ),
        ErrorKey::CheckinOutsideWindow => pair(
            lang,
            "签到于活动开始前 2 小时开放，至开始后 12 小时关闭",
            "Check-in opens 2 hours before the event starts and closes 12 hours after it starts",
        ),
        ErrorKey::CheckinCodeAmbiguous => pair(
            lang,
            "此签到码对应多个活动，请扫描该活动页面上的二维码签到",
            "This code matches more than one event; scan the QR code on the event's own page",
        ),
        ErrorKey::MembersOnlyAttendance => pair(
            lang,
            "出席签到仅限正式会员",
            "Attendance check-in is for members only",
        ),
        ErrorKey::EventNotOpenToGroup => pair(
            lang,
            "此活动不对您所属的群体开放",
            "This event is not open to your groups",
        ),
        ErrorKey::JoinAsRequired => pair(
            lang,
            "请选择您以哪个群体参加",
            "Choose which group you are joining as",
        ),
        ErrorKey::JoinAsNotAllowed => pair(
            lang,
            "您不能以这个群体参加此活动",
            "You can't join this event as that group",
        ),
        ErrorKey::InvalidParentGroup => pair(
            lang,
            "上级群体无效：不能形成循环，且最多三层",
            "That parent group isn't allowed: no loops, and at most three levels",
        ),
        ErrorKey::EventRideNeedsSignup => pair(
            lang,
            "请先报名参加此活动，再申请接送",
            "Sign up for the event before asking for a ride to it",
        ),
        ErrorKey::EventDriveNeedsSignup => pair(
            lang,
            "请先报名参加此活动，再自愿接送",
            "Sign up for the event before volunteering to drive for it",
        ),
        ErrorKey::DuplicateEventRide => pair(
            lang,
            "您已为此活动申请了接送，请在「我的接送」中查看",
            "You already have a ride request for this event; check My rides",
        ),
        ErrorKey::DriverOutsideGroup => pair(
            lang,
            "此接送只开放给该群体的司机，交通组可另行指派",
            "Only drivers from this rider's group can take this ride; transport staff can assign others",
        ),
        ErrorKey::VisitorLinkInvalid => pair(lang, "此链接无效", "This link isn't valid"),
        ErrorKey::VisitorNotOpenYet => pair(lang, "此链接尚未开放", "This link isn't open yet"),
        ErrorKey::VisitorLinkUsed => pair(
            lang,
            "此链接已在另一部设备上使用，请向邀请人索取新链接",
            "This link was already used on another device. Ask the person who invited you for a new one",
        ),
        ErrorKey::VisitorJourneyEnded => pair(
            lang,
            "此行程已结束，感谢您的参与！",
            "This journey has ended. Thank you for coming!",
        ),
        ErrorKey::VisitorNameRequired => {
            pair(lang, "请填写访客姓名", "Enter the visitor's name")
        },
        ErrorKey::OnlyGoingCanInviteVisitor => pair(
            lang,
            "只有已报名参加的会员或活动负责人可以邀请访客",
            "Only members going to the event, or its organiser, can invite a visitor",
        ),
        ErrorKey::InvalidPassCode => pair(
            lang,
            "找不到对应的活动通行码",
            "No matching member pass code found for this event",
        ),
        ErrorKey::CarePassClosed => pair(
            lang,
            "此平安接送追踪链接已关闭或过期",
            "This safe-arrival status link is closed or expired",
        ),
        ErrorKey::CarePassNotOpenYet => pair(
            lang,
            "此链接将于接送前 24 小时开放",
            "This link opens 24 hours before pickup",
        ),
        ErrorKey::MileageAuthorisationRestricted => pair(
            lang,
            "只有超级管理员、会长或副会长可以允许活动报销里程车费",
            "Only the super admin, President or Vice-President can allow an event to be claimable for mileage",
        ),
        ErrorKey::EventNotDraft => pair(lang, "此活动不是草稿状态", "This event is not a draft"),
        ErrorKey::EventCannotHideWithSignups => pair(
            lang,
            "已有会员报名或预约接送，无法退回草稿",
            "Cannot hide to draft while active signups or rides exist",
        ),
        ErrorKey::EventMileageNotClaimable => pair(
            lang,
            "此活动未开放车贴报销",
            "This event is not authorised for mileage reimbursement",
        ),
        // --- rides ---
        ErrorKey::InvalidPickupTime => pair(
            lang,
            "请填写正确的接送时间",
            "Please enter a valid pickup time",
        ),
        ErrorKey::PickupTimeInPast => {
            pair(lang, "接送时间不能早于现在", "Pickup time cannot be in the past")
        },
        ErrorKey::SeatsRange => pair(lang, "乘车人数需为 1–6 位", "Seats must be between 1 and 6"),
        ErrorKey::AddressAndDestinationRequired => pair(
            lang,
            "请填写上车地址及目的地",
            "Please enter pickup address and destination",
        ),
        ErrorKey::PickupAreaRequired => {
            pair(lang, "请选择接送地区", "Please choose a pickup area")
        },
        ErrorKey::RiderNameRequired => pair(
            lang,
            "代订时必须填写实际乘车人姓名",
            "Rider name is required when booking for others",
        ),
        ErrorKey::CannotViewEvent => pair(lang, "您无法查看此活动", "You cannot view this event"),
        ErrorKey::CannotPickOwnRide => pair(
            lang,
            "不能选择自己的接送报名",
            "You cannot pick your own ride request",
        ),
        ErrorKey::FillVehicleDetailsFirst => pair(
            lang,
            "请先在司机设置中填写车辆资料",
            "Please add your vehicle details in driver settings first",
        ),
        ErrorKey::NotEnoughSeatsSlot { load, cap } => match lang {
            Lang::Zh => format!("座位不足：该时段已安排 {load} 位，可提供 {cap} 位。如需多载，请在司机设置开启共乘模式。"),
            Lang::En => format!("Not enough seats: {load} booked in this slot, {cap} available. Enable carpool mode in driver settings to carry more."),
        },
        ErrorKey::RidePickedByAnotherDriver => pair(
            lang,
            "此报名已被其他司机选择",
            "This request has been picked by another driver",
        ),
        ErrorKey::OnlyPassengerCanRespond => {
            pair(lang, "只有乘客本人可以回应", "Only the passenger can respond")
        },
        ErrorKey::TripAlreadyCompleted => {
            pair(lang, "行程已完成", "This ride has been completed")
        },
        ErrorKey::StartTripFirst => pair(lang, "请先开始行程", "Start the trip first"),
        ErrorKey::PassengerAlreadyPickedUp => pair(
            lang,
            "乘客已上车，不能记录为未到场",
            "The passenger has been picked up and can't be marked as a no-show",
        ),
        ErrorKey::NoShowTooEarly => pair(
            lang,
            "接送时间未到，不能记录为未到场；请先开始行程并等候乘客",
            "Pickup time has not passed yet; start the trip and wait for the passenger before recording a no-show",
        ),
        ErrorKey::RideStartTooEarly => pair(
            lang,
            "该接送距出发超过 48 小时，暂不能提前开始行程。",
            "This ride is more than 48 hours away and cannot be started yet.",
        ),
        ErrorKey::InvalidLocation => pair(lang, "位置无效", "Invalid location"),
        ErrorKey::MaxLiveDriversReached { live, limit } => match lang {
            Lang::Zh => format!("目前已有 {live} 位司机在行程中（上限 {limit}），请稍后或联系交通组。"),
            Lang::En => format!("There are already {live} drivers on trips (limit {limit}); try again later or contact transport staff."),
        },
        ErrorKey::RideStatusChanged => pair(
            lang,
            "接送状态已改变，请重新整理",
            "Ride status has changed, please refresh",
        ),
        ErrorKey::GroupChatClosed => pair(
            lang,
            "本趟群聊已关闭",
            "The group chat for this trip is closed",
        ),
        ErrorKey::GroupChatNotApproved => pair(
            lang,
            "行程获批准后才开放群聊",
            "Group chat opens once the trip is approved",
        ),
        ErrorKey::OnlyTripMembersCanViewChat => pair(
            lang,
            "只有本趟成员可以查看群聊",
            "Only members of this trip can view the chat",
        ),
        ErrorKey::InvalidMessageLength => {
            pair(lang, "讯息长度不正确", "Message length is invalid")
        },
        ErrorKey::InvalidReaction => pair(lang, "无法使用此表情回应", "That reaction isn't available"),
        ErrorKey::NoDriverYet => pair(lang, "尚未有司机", "No driver yet"),
        ErrorKey::DriverNotFound => pair(lang, "找不到此司机", "Driver not found"),
        ErrorKey::NotEnoughDriverSeats { load, cap } => match lang {
            Lang::Zh => format!("司机座位不足：已安排 {load} 位，可提供 {cap} 位"),
            Lang::En => format!("Not enough driver seats: {load} booked, {cap} available"),
        },
        ErrorKey::NotEnoughDriverSeatsReassign { load, cap } => match lang {
            Lang::Zh => format!("该司机座位不足：已安排 {load} 位，可提供 {cap} 位"),
            Lang::En => {
                format!("Not enough seats for this driver: {load} booked, {cap} available")
            }
        },
        ErrorKey::NotRideDriver => pair(
            lang,
            "您不是此接送的司机",
            "You are not the driver of this ride",
        ),
        ErrorKey::NotRidePassenger => pair(
            lang,
            "您不是此接送的乘客",
            "You are not the passenger of this ride",
        ),
        ErrorKey::CannotViewLocation => {
            pair(lang, "您无法查看此位置", "You cannot view this location")
        },
        ErrorKey::CannotViewRide => pair(lang, "您无法查看此接送", "You cannot view this ride"),
        ErrorKey::OnlyVolunteerDriversCanSet => pair(
            lang,
            "只有志愿司机可以设置",
            "Only volunteer drivers can change settings",
        ),
        ErrorKey::SpareSeatsRange => {
            pair(lang, "空余座位需为 1–7", "Spare seats must be between 1 and 7")
        },
        ErrorKey::VehicleModelAndPlateRequired => {
            pair(lang, "请填写车型及车牌", "Please enter vehicle model and plate")
        },
        ErrorKey::VehicleSeatsRange => pair(
            lang,
            "车辆座位数需为 2–9",
            "Vehicle seats must be between 2 and 9",
        ),
        ErrorKey::MemberNotVolunteerDriver => pair(
            lang,
            "此会员不是志愿司机",
            "This member is not a volunteer driver",
        ),
        ErrorKey::DriverCannotBePassenger => pair(
            lang,
            "司机不能是乘客本人",
            "The driver cannot be the passenger themselves",
        ),
        ErrorKey::OnlyPassengerOrStaffCanCancel => pair(
            lang,
            "只有乘客或交通组可以取消",
            "Only the passenger or transport staff can cancel",
        ),
        ErrorKey::OnlyVolunteerDriversCanView => {
            pair(lang, "只有志愿司机可以查看", "Only volunteer drivers can view")
        },
        ErrorKey::OnlyVolunteerDriversCanChoose => pair(
            lang,
            "只有志愿司机可以选择接送",
            "Only volunteer drivers can choose rides",
        ),
        ErrorKey::OnlyTrafficLeadCanApprove => pair(
            lang,
            "只有交通组组长可以审批接送安排",
            "Only the traffic lead can approve transport arrangements",
        ),
        ErrorKey::PlanDraftNotFound => pair(
            lang,
            "未找到接送安排草稿",
            "Transport arrangement draft not found",
        ),
        ErrorKey::DraftLockedByOther { name } => match lang {
            Lang::Zh => format!("{name} 正在编辑此草稿版本，请稍后再试或新建草稿版本"),
            Lang::En => format!(
                "{name} is currently editing this draft version. Wait or create a new draft version."
            ),
        },
        ErrorKey::DraftNotEditable => pair(
            lang,
            "此草稿版本已审批或已归档，请新建草稿版本",
            "This draft version is already approved or archived. Create a new draft version.",
        ),
        ErrorKey::RideDraftNotFound => pair(
            lang,
            "找不到该接送修改草稿",
            "Ride change draft not found.",
        ),
        // --- settlements ---
        ErrorKey::SettlementNameRequired => {
            pair(lang, "请填写结算名称", "Please enter a settlement name")
        },
        ErrorKey::AtLeastOneExpenseItem => pair(
            lang,
            "请至少填写一项开销",
            "Please add at least one expense item",
        ),
        ErrorKey::ExpenseItemNegativeOrBlank => pair(
            lang,
            "开销项目不能为负数或空白",
            "Expense items cannot be negative or blank",
        ),
        ErrorKey::AmountCannotBeNegative => {
            pair(lang, "金额不能为负数", "Amount cannot be negative")
        },
        ErrorKey::SubsidyCannotBeNegative => {
            pair(lang, "补贴不能为负数", "Subsidy cannot be negative")
        },
        ErrorKey::SubsidyExceedsTotal => pair(
            lang,
            "补贴不能超过开销总额",
            "Subsidy cannot exceed the total expenses",
        ),
        ErrorKey::SelectParticipants => {
            pair(lang, "请选择分摊成员", "Please select participants")
        },
        ErrorKey::DuplicateParticipant => pair(
            lang,
            "参与名单有重复",
            "Duplicate members in the participant list",
        ),
        ErrorKey::InvalidSplitMode => pair(lang, "分摊方式无效", "Invalid split mode"),
        ErrorKey::MemberAmountRequired => pair(
            lang,
            "请为每位成员填写金额",
            "Please enter an amount for each member",
        ),
        ErrorKey::CustomSplitMismatch { sum, total } => match lang {
            Lang::Zh => format!("个别金额合计 {sum} 与应分摊总额 {total} 不一致"),
            Lang::En => {
                format!("Individual amounts total {sum} but must equal the shared total {total}")
            }
        },
        ErrorKey::OnlyDraftsCanBeDeleted => {
            pair(lang, "只有草稿可以删除", "Only drafts can be deleted")
        },
        ErrorKey::OnlyOrganiserCanEditBill => {
            pair(lang, "只有发起者可以修改", "Only the organiser can edit this")
        },
        ErrorKey::OnlyOrganiserCanPublish => {
            pair(lang, "只有发起者可以发布", "Only the organiser can publish")
        },
        ErrorKey::OnlyOrganiserCanCloseBill => pair(
            lang,
            "只有发起者可以关闭账单",
            "Only the organiser can close this bill",
        ),
        ErrorKey::SettlementAlreadyPublished => pair(
            lang,
            "此结算已发布",
            "This settlement has already been published",
        ),
        ErrorKey::RevisionReasonRequired => pair(
            lang,
            "发布后修改金额，请填写修改原因",
            "After publishing, a revision reason is required to change amounts",
        ),
        ErrorKey::UnattendedMembers(count) => match lang {
            Lang::Zh => {
                format!("有 {count} 位成员尚未记录为“已出席”，请先在活动页面核实出席。")
            }
            Lang::En => format!(
                "{count} member(s) are not recorded as \"attended\" yet; please verify attendance on the event page first."
            ),
        },
        ErrorKey::OpenPaymentsRemain(count) => match lang {
            Lang::Zh => format!("尚有 {count} 位成员未确认付款"),
            Lang::En => format!("{count} member(s) have not confirmed payment yet"),
        },
        ErrorKey::PaidMembersCannotBeRemoved(count) => match lang {
            Lang::Zh => format!(
                "有 {count} 位成员已付款或已提交付款凭证，不能从名单移除。请先与对方处理退款，再在付款记录中重设其状态。"
            ),
            Lang::En => format!(
                "{count} member(s) have already paid or sent proof of payment, so they can't be removed. Sort out a refund with them first, then reset their payment."
            ),
        },
        ErrorKey::PayeeDetailsRequired => pair(
            lang,
            "请填写收款资料（TNG 手机号 / DuitNow / 银行）",
            "Please fill in payee details (TNG number / DuitNow / bank)",
        ),
        ErrorKey::OnlyPayeeCanVerify => {
            pair(lang, "只有收款者可以核对", "Only the payee can verify")
        },
        ErrorKey::ProofOnlyForOwnShare => pair(
            lang,
            "只能为自己的费用上传凭证",
            "You can only submit proof for your own share",
        ),
        ErrorKey::ProofNotNeededNow => pair(
            lang,
            "此费用目前不需要上传凭证",
            "Proof upload is not needed for this share at the moment",
        ),
        ErrorKey::UploadReceiptFirst => {
            pair(lang, "请先上传收据", "Please upload the receipt first")
        },
        ErrorKey::InvalidProofDocument => {
            pair(lang, "凭证无效", "Invalid proof document")
        },
        ErrorKey::TxnRefRequired => pair(
            lang,
            "请填写交易参考编号",
            "Please enter the transaction reference number",
        ),
        ErrorKey::DuplicateTxnOrProof => pair(
            lang,
            "此交易编号或收据已被使用，请确认是否重复上传",
            "This transaction reference or receipt has already been used; please check for a duplicate upload",
        ),
        ErrorKey::NeedMoreInfoReasonRequired => pair(
            lang,
            "请说明需补充的资料",
            "Please describe what information is needed",
        ),
        ErrorKey::NotOnCostSplitList => pair(
            lang,
            "您不在此分摊名单中",
            "You are not on this cost split's participant list",
        ),
        ErrorKey::BillClosedCannotEdit => pair(
            lang,
            "账单已关闭，不能修改",
            "This bill is closed and can no longer be edited",
        ),
        ErrorKey::OnlyOrganiserCanInitiateCostSplit => pair(
            lang,
            "只有活动发起者可以发起费用分摊",
            "Only the event organiser can create a cost split",
        ),
        // --- community ---
        ErrorKey::QuestionAndDetailsRequired => pair(
            lang,
            "请填写问题与说明",
            "Please enter your question and details",
        ),
        ErrorKey::RequestAlreadyClosed => {
            pair(lang, "此求助已结案", "This request has already been closed")
        },
        ErrorKey::ReplyContentRequired => pair(lang, "请填写内容", "Please enter your reply"),
        ErrorKey::LanguageInvalid => {
            pair(lang, "语言只支持中文或英文", "Language must be zh or en")
        },
        ErrorKey::TitleAndContentRequired => pair(
            lang,
            "请填写标题及内容",
            "Please enter both a title and content",
        ),
        ErrorKey::GuideTitleRequired => pair(
            lang,
            "请至少填写一种语言的指南标题",
            "Enter the guide title in at least one language",
        ),
        ErrorKey::GuideAudienceInvalid => pair(
            lang,
            "指南对象只支持会员或职员",
            "Guide audience must be member or staff",
        ),
        ErrorKey::HelpAttachmentInvalid => pair(
            lang,
            "只能附上您自己上传的图片",
            "Attach a photo you uploaded yourself",
        ),
        ErrorKey::GuideSlugRequired => pair(
            lang,
            "请填写有效的 slug（小写字母、数字、连字符）",
            "Enter a valid slug (lowercase letters, numbers, dashes)",
        ),
        ErrorKey::GuideSlugExists => {
            pair(lang, "该 slug 已被使用", "That slug is already in use")
        },
        ErrorKey::GuideLinkInvalid => pair(
            lang,
            "步骤链接必须是应用内路径（以 / 开头）",
            "A step link must be an in-app path starting with /",
        ),
        ErrorKey::GuideStepInvalid => pair(
            lang,
            "每个步骤至少填写一种语言的标题；最多 30 个步骤",
            "Every step needs a title in at least one language; 30 steps max",
        ),
        ErrorKey::OnlyLinkOwnRides => {
            pair(lang, "只能关联自己的接送", "You can only link your own rides")
        },
        ErrorKey::AmountRangeInvalid => pair(
            lang,
            "金额需介于 RM0.01 – RM500",
            "Amount must be between RM0.01 and RM500",
        ),
        ErrorKey::PayeeNameAndPhoneRequired => pair(
            lang,
            "请填写收款人姓名及手机号（TNG / DuitNow）",
            "Please enter the payee name and phone (TNG / DuitNow)",
        ),
        ErrorKey::ReceiptRequired => pair(lang, "请上传收据", "Please upload a receipt"),
        ErrorKey::OnlyReturnedReimbCanBeResubmitted => pair(
            lang,
            "只有被退回的申请可以补资料重新提交",
            "Only returned requests can be resubmitted",
        ),
        ErrorKey::ReimbAlreadyReviewed => {
            pair(lang, "此申请已审核", "This request has already been reviewed")
        },
        ErrorKey::CannotReviewOwnRequest => {
            pair(lang, "不能审核自己的申请", "You cannot review your own request")
        },
        ErrorKey::OnlyApprovedReimbCanBePaid => pair(
            lang,
            "只有已批准的申请可以付款",
            "Only approved requests can be paid",
        ),
        ErrorKey::CannotPayOwnRequest => {
            pair(lang, "不能为自己的申请付款", "You cannot pay your own request")
        },
        ErrorKey::CannotPayOwnApproval => pair(
            lang,
            "批准与付款需由不同的人处理：此申请由您批准，请交给另一位财务同工付款",
            "Approving and paying need two people: you approved this request, so another finance member must pay it",
        ),
        ErrorKey::VisitorReimbNeedsDriver => pair(
            lang,
            "请先为这位访客选好所乘的车：特别报销付给该司机",
            "Choose the car this visitor rode in first: the special reimbursement pays that driver",
        ),
        ErrorKey::VisitorReimbAlreadyLive => pair(
            lang,
            "这位访客已有一笔特别报销在处理中或已批准；只有被拒绝后才能再申请",
            "This visitor already has a special reimbursement in progress or approved; a new one is only possible after it is rejected",
        ),
        ErrorKey::AmountMustBePositive => pair(
            lang,
            "金额需大于 RM0",
            "The amount must be more than RM0",
        ),
        ErrorKey::VisitorHasReimbursement => pair(
            lang,
            "这位访客有特别报销记录，不能删除",
            "This visitor has a special reimbursement on record and can't be removed",
        ),
        ErrorKey::ReimbursementAlreadyClaimed => pair(
            lang,
            "此收据或此趟接送已有报销申请，请勿重复申请",
            "This receipt or ride already has a reimbursement request; please don't claim it twice",
        ),
        ErrorKey::EventRequiredForReimbursement => pair(
            lang,
            "Grab 报销需关联活动",
            "Grab reimbursement requires an event",
        ),
        ErrorKey::EventReimbursementNeedsSignup => pair(
            lang,
            "请先报名参加此活动，才能申请 Grab 报销",
            "You must be registered for the event to claim Grab reimbursement",
        ),
        ErrorKey::PayeeVerificationRequired => pair(
            lang,
            "请先核对收款人姓名、手机号及 DuitNow 收款去向",
            "Please verify the payee name, phone and DuitNow destination first",
        ),
        ErrorKey::ReimbursementProcessed => {
            pair(lang, "此报销已处理", "This claim has already been handled")
        },
        ErrorKey::ReasonRequired => pair(lang, "请填写原因", "Please provide a reason"),
        ErrorKey::MonthFormatInvalid => pair(
            lang,
            "月份格式应为 YYYY-MM",
            "Month must be in YYYY-MM format",
        ),
        ErrorKey::BatchEmpty => pair(
            lang,
            "没有符合条件可加入批次的已批准报销",
            "No eligible approved reimbursements available for this batch",
        ),
        ErrorKey::BatchAlreadyPaid => pair(
            lang,
            "此付款批次已完成付款",
            "This payout batch has already been paid",
        ),
        ErrorKey::CannotPayOwnBatch => pair(
            lang,
            "创建与付款需由不同的人处理：此付款批次由您创建，请交给另一位财务同工付款",
            "Creating and paying a batch need two people: you created this payout batch, so another finance member must pay it",
        ),
        ErrorKey::TelegramPairingRequired => pair(
            lang,
            "请使用一键连接机器人绑定 Telegram，无法手动填写 Chat ID",
            "Please connect Telegram using the one-tap bot link instead of entering a Chat ID manually",
        ),
        // --- files ---
        ErrorKey::NoFileReceived => pair(lang, "没有收到文件", "No file received"),
        ErrorKey::FileTooLarge => pair(lang, "文件不能超过 8MB", "File cannot exceed 8MB"),
        ErrorKey::InvalidFileType => pair(
            lang,
            "只接受图片（JPG/PNG/WEBP/HEIC）或 PDF",
            "Only images (JPG/PNG/WEBP/HEIC) or PDF are accepted",
        ),
        ErrorKey::UploadFailed => pair(lang, "上传失败", "Upload failed"),
        ErrorKey::UploadQuotaReached => pair(
            lang,
            "今天上传的文件太多，请明天再试",
            "You have uploaded too many files today; please try again tomorrow",
        ),
        ErrorKey::InvalidReceipt => pair(lang, "收据无效", "Invalid receipt"),
        ErrorKey::InvalidPhoto => pair(lang, "照片无效", "Invalid photo"),
        ErrorKey::CannotViewFile => pair(lang, "您无法查看此文件", "You cannot view this file"),
        // --- family ---
        ErrorKey::FamilyActiveOnly => pair(
            lang,
            "账号通过审核后才能建立或邀请家人",
            "You can create a family or add someone after an admin approves your account",
        ),
        ErrorKey::AlreadyInFamily => pair(lang, "已经在一个家庭里了", "Already in a family"),
        ErrorKey::FamilyRequestPending => pair(
            lang,
            "这个号码已有另一个家庭的待处理邀请",
            "This number already has an open request from another family",
        ),
        ErrorKey::FamilyOwnPhone => pair(lang, "这是你自己的号码", "That is your own number"),
        ErrorKey::FamilyPhoneAmbiguous => pair(
            lang,
            "这个号码对应多位会员，请联系管理员",
            "This number matches more than one member. Ask an admin",
        ),
        ErrorKey::FamilyPhoneUnavailable => pair(
            lang,
            "这个号码无法加入，请联系管理员",
            "This number cannot be added. Ask an admin",
        ),
        ErrorKey::FamilyFull { max } => match lang {
            Lang::Zh => format!("一个家庭最多 {max} 人"),
            Lang::En => format!("A family can have at most {max} people"),
        },
        ErrorKey::FamilyOwnerCannotLeave => pair(
            lang,
            "户主请删除整个家庭，而不能退出",
            "The owner deletes the family instead of leaving",
        ),
    }
}
