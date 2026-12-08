use crate::json::Json;
use crate::protocol::helpers::ProtocolError;
use crate::protocol::helpers::{
    as_object, field, get_bool, get_f64, get_opt_f64, get_opt_f64_vec, get_opt_str, get_str,
    get_u64, opt_field,
};
use crate::protocol::traits::{FromJson, ToJson};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactorType {
    Cstr,
    Batch,
    Pfr,
}

impl ToJson for ReactorType {
    fn to_json(&self) -> Json {
        match self {
            ReactorType::Cstr => Json::string("cstr"),
            ReactorType::Batch => Json::string("batch"),
            ReactorType::Pfr => Json::string("pfr"),
        }
    }
}

impl FromJson for ReactorType {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "cstr" => Ok(ReactorType::Cstr),
                "batch" => Ok(ReactorType::Batch),
                "pfr" => Ok(ReactorType::Pfr),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Tipo de reactor desconocido: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para reactor_type".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Teacher,
    Student,
}

impl ToJson for Role {
    fn to_json(&self) -> Json {
        match self {
            Role::Teacher => Json::string("teacher"),
            Role::Student => Json::string("student"),
        }
    }
}

impl FromJson for Role {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "teacher" => Ok(Role::Teacher),
                "student" => Ok(Role::Student),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Rol desconocido: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para role".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccessMode {
    #[default]
    Editor,
    Viewer,
}

impl ToJson for AccessMode {
    fn to_json(&self) -> Json {
        match self {
            AccessMode::Editor => Json::string("editor"),
            AccessMode::Viewer => Json::string("viewer"),
        }
    }
}

impl FromJson for AccessMode {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "editor" => Ok(AccessMode::Editor),
                "viewer" | "visualizador" => Ok(AccessMode::Viewer),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Modo de acceso desconocido: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para access_mode".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuestAccessPolicy {
    #[default]
    EditorOrViewer,
    ViewerOnly,
}

impl ToJson for GuestAccessPolicy {
    fn to_json(&self) -> Json {
        match self {
            GuestAccessPolicy::EditorOrViewer => Json::string("editor_or_viewer"),
            GuestAccessPolicy::ViewerOnly => Json::string("viewer_only"),
        }
    }
}

impl FromJson for GuestAccessPolicy {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "editor_or_viewer" => Ok(GuestAccessPolicy::EditorOrViewer),
                "viewer_only" => Ok(GuestAccessPolicy::ViewerOnly),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Política de invitados desconocida: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para guest_policy".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimSpeed {
    Paused,
    X1,
    X5,
    X10,
    X50,
}

impl ToJson for SimSpeed {
    fn to_json(&self) -> Json {
        match self {
            SimSpeed::Paused => Json::string("paused"),
            SimSpeed::X1 => Json::string("x1"),
            SimSpeed::X5 => Json::string("x5"),
            SimSpeed::X10 => Json::string("x10"),
            SimSpeed::X50 => Json::string("x50"),
        }
    }
}

impl FromJson for SimSpeed {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "paused" => Ok(SimSpeed::Paused),
                "x1" => Ok(SimSpeed::X1),
                "x5" => Ok(SimSpeed::X5),
                "x10" => Ok(SimSpeed::X10),
                "x50" => Ok(SimSpeed::X50),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Velocidad de simulación desconocida: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para speed".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchPhaseDto {
    Idle,
    Charging,
    Reacting,
    Draining,
}

impl ToJson for BatchPhaseDto {
    fn to_json(&self) -> Json {
        match self {
            BatchPhaseDto::Idle => Json::string("idle"),
            BatchPhaseDto::Charging => Json::string("charging"),
            BatchPhaseDto::Reacting => Json::string("reacting"),
            BatchPhaseDto::Draining => Json::string("draining"),
        }
    }
}

impl FromJson for BatchPhaseDto {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "idle" => Ok(BatchPhaseDto::Idle),
                "charging" => Ok(BatchPhaseDto::Charging),
                "reacting" => Ok(BatchPhaseDto::Reacting),
                "draining" => Ok(BatchPhaseDto::Draining),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Fase de batch desconocida: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para batch_phase".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOpDto {
    Charge,
    StartReaction,
    Drain,
}

impl ToJson for BatchOpDto {
    fn to_json(&self) -> Json {
        match self {
            BatchOpDto::Charge => Json::string("charge"),
            BatchOpDto::StartReaction => Json::string("start_reaction"),
            BatchOpDto::Drain => Json::string("drain"),
        }
    }
}

impl FromJson for BatchOpDto {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "charge" => Ok(BatchOpDto::Charge),
                "start_reaction" => Ok(BatchOpDto::StartReaction),
                "drain" => Ok(BatchOpDto::Drain),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Operación batch desconocida: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para batch op".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScenarioKind {
    Startup,
    Servo,
    Regulatory,
}

impl ToJson for ScenarioKind {
    fn to_json(&self) -> Json {
        match self {
            ScenarioKind::Startup => Json::string("arranque"),
            ScenarioKind::Servo => Json::string("servo"),
            ScenarioKind::Regulatory => Json::string("regulatorio"),
        }
    }
}

impl FromJson for ScenarioKind {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        match json {
            Json::Str(s) => match s.as_str() {
                "arranque" | "startup" => Ok(ScenarioKind::Startup),
                "servo" => Ok(ScenarioKind::Servo),
                "regulatorio" | "regulatory" => Ok(ScenarioKind::Regulatory),
                other => Err(ProtocolError::InvalidValue(format!(
                    "Escenario desconocido: '{}'",
                    other
                ))),
            },
            _ => Err(ProtocolError::InvalidFieldType(
                "Se esperaba un string para scenario".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PerturbationKind {
    FeedTempStep { delta_t0_k: f64 },
    FeedFlowStep { delta_f: f64 },
    FeedConcStep { delta_ca0: f64, delta_cb0: f64 },
    JacketTempStep { delta_tj0_k: f64 },
}

impl ToJson for PerturbationKind {
    fn to_json(&self) -> Json {
        match self {
            PerturbationKind::FeedTempStep { delta_t0_k } => Json::Obj(vec![
                ("kind".to_string(), Json::string("feed_temp_step")),
                ("delta_t0_k".to_string(), Json::from_f64(*delta_t0_k)),
            ]),
            PerturbationKind::FeedFlowStep { delta_f } => Json::Obj(vec![
                ("kind".to_string(), Json::string("feed_flow_step")),
                ("delta_f".to_string(), Json::from_f64(*delta_f)),
            ]),
            PerturbationKind::FeedConcStep {
                delta_ca0,
                delta_cb0,
            } => Json::Obj(vec![
                ("kind".to_string(), Json::string("feed_conc_step")),
                ("delta_ca0".to_string(), Json::from_f64(*delta_ca0)),
                ("delta_cb0".to_string(), Json::from_f64(*delta_cb0)),
            ]),
            PerturbationKind::JacketTempStep { delta_tj0_k } => Json::Obj(vec![
                ("kind".to_string(), Json::string("jacket_temp_step")),
                ("delta_tj0_k".to_string(), Json::from_f64(*delta_tj0_k)),
            ]),
        }
    }
}

impl FromJson for PerturbationKind {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let kind = get_str(obj, "kind")?;
        match kind.as_str() {
            "feed_temp_step" => Ok(PerturbationKind::FeedTempStep {
                delta_t0_k: get_f64(obj, "delta_t0_k")?,
            }),
            "feed_flow_step" => Ok(PerturbationKind::FeedFlowStep {
                delta_f: get_f64(obj, "delta_f")?,
            }),
            "feed_conc_step" => Ok(PerturbationKind::FeedConcStep {
                delta_ca0: get_f64(obj, "delta_ca0")?,
                delta_cb0: get_f64(obj, "delta_cb0")?,
            }),
            "jacket_temp_step" => Ok(PerturbationKind::JacketTempStep {
                delta_tj0_k: get_f64(obj, "delta_tj0_k")?,
            }),
            other => Err(ProtocolError::UnknownType(format!(
                "Tipo de perturbación desconocido: '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateRoomRequest {
    pub reactor_type: ReactorType,
    pub seed: u64,
    pub guest_policy: GuestAccessPolicy,
}

impl ToJson for CreateRoomRequest {
    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("reactor_type".to_string(), self.reactor_type.to_json()),
            ("seed".to_string(), Json::from_u64(self.seed)),
            ("guest_policy".to_string(), self.guest_policy.to_json()),
        ])
    }
}

impl FromJson for CreateRoomRequest {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let reactor_type_json = field(obj, "reactor_type")?;
        let reactor_type = ReactorType::from_json(reactor_type_json)?;
        let seed = get_u64(obj, "seed")?;
        let guest_policy = match opt_field(obj, "guest_policy") {
            None | Some(Json::Null) => GuestAccessPolicy::EditorOrViewer,
            Some(j) => GuestAccessPolicy::from_json(j)?,
        };
        Ok(CreateRoomRequest {
            reactor_type,
            seed,
            guest_policy,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateRoomResponse {
    pub room_id: String,
    pub creator_token: Option<String>,
}

impl ToJson for CreateRoomResponse {
    fn to_json(&self) -> Json {
        let token_json = self
            .creator_token
            .as_deref()
            .map_or(Json::Null, Json::string);
        Json::Obj(vec![
            ("room_id".to_string(), Json::string(&self.room_id)),
            ("creator_token".to_string(), token_json),
        ])
    }
}

impl FromJson for CreateRoomResponse {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let room_id = get_str(obj, "room_id")?;
        let creator_token = get_opt_str(obj, "creator_token")?;
        Ok(CreateRoomResponse {
            room_id,
            creator_token,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInfoResponse {
    pub room_id: String,
    pub reactor_type: ReactorType,
    pub guest_policy: GuestAccessPolicy,
}

impl ToJson for RoomInfoResponse {
    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("room_id".to_string(), Json::string(&self.room_id)),
            ("reactor_type".to_string(), self.reactor_type.to_json()),
            ("guest_policy".to_string(), self.guest_policy.to_json()),
        ])
    }
}

impl FromJson for RoomInfoResponse {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let room_id = get_str(obj, "room_id")?;
        let reactor_type = ReactorType::from_json(field(obj, "reactor_type")?)?;
        let guest_policy = match opt_field(obj, "guest_policy") {
            None | Some(Json::Null) => GuestAccessPolicy::EditorOrViewer,
            Some(j) => GuestAccessPolicy::from_json(j)?,
        };
        Ok(RoomInfoResponse {
            room_id,
            reactor_type,
            guest_policy,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchOpRequest {
    pub op: BatchOpDto,
    pub client_seq: u64,
}

impl ToJson for BatchOpRequest {
    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("op".to_string(), self.op.to_json()),
            ("client_seq".to_string(), Json::from_u64(self.client_seq)),
        ])
    }
}

impl FromJson for BatchOpRequest {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let op_json = field(obj, "op")?;
        let op = BatchOpDto::from_json(op_json)?;
        let client_seq = get_u64(obj, "client_seq")?;
        Ok(BatchOpRequest { op, client_seq })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CommandPayload {
    SetValveManual {
        opening_pct: f64,
        client_seq: u64,
    },
    SetPidMode {
        auto: bool,
        setpoint_k: f64,
        client_seq: u64,
    },
    SetPidParams {
        kp: f64,
        ti: f64,
        td: f64,
        client_seq: u64,
    },
    SetFeed {
        f: f64,
        ca0: f64,
        cb0: f64,
        t0: f64,
        client_seq: u64,
    },
    InjectPerturbation {
        kind: PerturbationKind,
        client_seq: u64,
    },
    SetSimSpeed {
        speed: SimSpeed,
    },
    Rewind {
        target_sim_time_s: f64,
    },
    ApplyScenario {
        scenario: ScenarioKind,
        client_seq: u64,
    },
}

impl ToJson for CommandPayload {
    fn to_json(&self) -> Json {
        match self {
            CommandPayload::SetValveManual {
                opening_pct,
                client_seq,
            } => Json::Obj(vec![
                ("command".to_string(), Json::string("set_valve_manual")),
                ("opening_pct".to_string(), Json::from_f64(*opening_pct)),
                ("client_seq".to_string(), Json::from_u64(*client_seq)),
            ]),
            CommandPayload::SetPidMode {
                auto,
                setpoint_k,
                client_seq,
            } => Json::Obj(vec![
                ("command".to_string(), Json::string("set_pid_mode")),
                ("auto".to_string(), Json::Bool(*auto)),
                ("setpoint_k".to_string(), Json::from_f64(*setpoint_k)),
                ("client_seq".to_string(), Json::from_u64(*client_seq)),
            ]),
            CommandPayload::SetPidParams {
                kp,
                ti,
                td,
                client_seq,
            } => Json::Obj(vec![
                ("command".to_string(), Json::string("set_pid_params")),
                ("kp".to_string(), Json::from_f64(*kp)),
                ("ti".to_string(), Json::from_f64(*ti)),
                ("td".to_string(), Json::from_f64(*td)),
                ("client_seq".to_string(), Json::from_u64(*client_seq)),
            ]),
            CommandPayload::SetFeed {
                f,
                ca0,
                cb0,
                t0,
                client_seq,
            } => Json::Obj(vec![
                ("command".to_string(), Json::string("set_feed")),
                ("f".to_string(), Json::from_f64(*f)),
                ("ca0".to_string(), Json::from_f64(*ca0)),
                ("cb0".to_string(), Json::from_f64(*cb0)),
                ("t0".to_string(), Json::from_f64(*t0)),
                ("client_seq".to_string(), Json::from_u64(*client_seq)),
            ]),
            CommandPayload::InjectPerturbation { kind, client_seq } => Json::Obj(vec![
                ("command".to_string(), Json::string("inject_perturbation")),
                ("kind".to_string(), kind.to_json()),
                ("client_seq".to_string(), Json::from_u64(*client_seq)),
            ]),
            CommandPayload::SetSimSpeed { speed } => Json::Obj(vec![
                ("command".to_string(), Json::string("set_sim_speed")),
                ("speed".to_string(), speed.to_json()),
            ]),
            CommandPayload::Rewind { target_sim_time_s } => Json::Obj(vec![
                ("command".to_string(), Json::string("rewind")),
                (
                    "target_sim_time_s".to_string(),
                    Json::from_f64(*target_sim_time_s),
                ),
            ]),
            CommandPayload::ApplyScenario {
                scenario,
                client_seq,
            } => Json::Obj(vec![
                ("command".to_string(), Json::string("apply_scenario")),
                ("scenario".to_string(), scenario.to_json()),
                ("client_seq".to_string(), Json::from_u64(*client_seq)),
            ]),
        }
    }
}

impl FromJson for CommandPayload {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let cmd = match crate::protocol::helpers::opt_field(obj, "command") {
            Some(Json::Str(s)) => s.clone(),
            _ => match crate::protocol::helpers::opt_field(obj, "tipo") {
                Some(Json::Str(s)) => s.clone(),
                _ => return Err(ProtocolError::MissingField("command".to_string())),
            },
        };

        match cmd.as_str() {
            "set_valve_manual" => Ok(CommandPayload::SetValveManual {
                opening_pct: get_f64(obj, "opening_pct")?,
                client_seq: get_u64(obj, "client_seq")?,
            }),
            "set_pid_mode" => Ok(CommandPayload::SetPidMode {
                auto: get_bool(obj, "auto")?,
                setpoint_k: get_f64(obj, "setpoint_k")?,
                client_seq: get_u64(obj, "client_seq")?,
            }),
            "set_pid_params" => Ok(CommandPayload::SetPidParams {
                kp: get_f64(obj, "kp")?,
                ti: get_f64(obj, "ti")?,
                td: get_f64(obj, "td")?,
                client_seq: get_u64(obj, "client_seq")?,
            }),
            "set_feed" => Ok(CommandPayload::SetFeed {
                f: get_f64(obj, "f")?,
                ca0: get_f64(obj, "ca0")?,
                cb0: get_f64(obj, "cb0")?,
                t0: get_f64(obj, "t0")?,
                client_seq: get_u64(obj, "client_seq")?,
            }),
            "inject_perturbation" => {
                let kind_json = field(obj, "kind")?;
                let kind = PerturbationKind::from_json(kind_json)?;
                let client_seq = get_u64(obj, "client_seq")?;
                Ok(CommandPayload::InjectPerturbation { kind, client_seq })
            }
            "set_sim_speed" => {
                let speed_json = field(obj, "speed")?;
                let speed = SimSpeed::from_json(speed_json)?;
                Ok(CommandPayload::SetSimSpeed { speed })
            }
            "rewind" => Ok(CommandPayload::Rewind {
                target_sim_time_s: get_f64(obj, "target_sim_time_s")?,
            }),
            "apply_scenario" => {
                let scenario_json = field(obj, "scenario")?;
                let scenario = ScenarioKind::from_json(scenario_json)?;
                let client_seq = get_u64(obj, "client_seq")?;
                Ok(CommandPayload::ApplyScenario {
                    scenario,
                    client_seq,
                })
            }
            other => Err(ProtocolError::UnknownType(format!(
                "Comando desconocido: '{}'",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JoinRoomRequest {
    pub user_name: String,
    pub role: Role,
    pub access_mode: AccessMode,
    pub creator_token: Option<String>,
}

impl ToJson for JoinRoomRequest {
    fn to_json(&self) -> Json {
        let token_json = self
            .creator_token
            .as_deref()
            .map_or(Json::Null, Json::string);
        Json::Obj(vec![
            ("user_name".to_string(), Json::string(&self.user_name)),
            ("role".to_string(), self.role.to_json()),
            ("access_mode".to_string(), self.access_mode.to_json()),
            ("creator_token".to_string(), token_json),
        ])
    }
}

impl FromJson for JoinRoomRequest {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let user_name = get_str(obj, "user_name")?;
        let role_json = field(obj, "role")?;
        let role = Role::from_json(role_json)?;
        let access_mode = match opt_field(obj, "access_mode") {
            None | Some(Json::Null) => AccessMode::Editor,
            Some(j) => AccessMode::from_json(j)?,
        };
        let creator_token = get_opt_str(obj, "creator_token")?;
        Ok(JoinRoomRequest {
            user_name,
            role,
            access_mode,
            creator_token,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveUserDto {
    pub user_name: String,
    pub role: Role,
    pub access_mode: AccessMode,
    pub last_control: Option<String>,
}

impl ToJson for ActiveUserDto {
    fn to_json(&self) -> Json {
        let mut fields = vec![
            ("user_name".to_string(), Json::string(&self.user_name)),
            ("role".to_string(), self.role.to_json()),
            ("access_mode".to_string(), self.access_mode.to_json()),
        ];
        if let Some(ctrl) = &self.last_control {
            fields.push(("last_control".to_string(), Json::string(ctrl)));
        } else {
            fields.push(("last_control".to_string(), Json::Null));
        }
        Json::Obj(fields)
    }
}

impl FromJson for ActiveUserDto {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let user_name = get_str(obj, "user_name")?;
        let role_json = field(obj, "role")?;
        let role = Role::from_json(role_json)?;
        let access_mode = match opt_field(obj, "access_mode") {
            None | Some(Json::Null) => AccessMode::Editor,
            Some(j) => AccessMode::from_json(j)?,
        };
        let last_control = get_opt_str(obj, "last_control")?;
        Ok(ActiveUserDto {
            user_name,
            role,
            access_mode,
            last_control,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomEvent {
    pub event_id: u64,
    pub sim_time_s: f64,
    pub user_name: String,
    pub role: Role,
    pub description: String,
}

impl ToJson for RoomEvent {
    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("event_id".to_string(), Json::from_u64(self.event_id)),
            ("sim_time_s".to_string(), Json::from_f64(self.sim_time_s)),
            ("user_name".to_string(), Json::string(&self.user_name)),
            ("role".to_string(), self.role.to_json()),
            ("description".to_string(), Json::string(&self.description)),
        ])
    }
}

impl FromJson for RoomEvent {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let event_id = get_u64(obj, "event_id")?;
        let sim_time_s = get_f64(obj, "sim_time_s")?;
        let user_name = get_str(obj, "user_name")?;
        let role = Role::from_json(field(obj, "role")?)?;
        let description = get_str(obj, "description")?;
        Ok(RoomEvent {
            event_id,
            sim_time_s,
            user_name,
            role,
            description,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TelemetrySample {
    pub seq_id: u64,
    pub epoch: u64,
    pub sim_time_s: f64,
    pub ca: f64,
    pub cb: f64,
    pub t_real: f64,
    pub t_measured: f64,
    pub tj: f64,
    pub valve_cmd_pct: f64,
    pub pid_sp: f64,
    pub stiffness_warning: bool,
    pub batch_phase: Option<BatchPhaseDto>,
    pub axial_ca: Option<Vec<f64>>,
    pub axial_t: Option<Vec<f64>>,
}

impl ToJson for TelemetrySample {
    fn to_json(&self) -> Json {
        let mut fields = vec![
            ("seq_id".to_string(), Json::from_u64(self.seq_id)),
            ("epoch".to_string(), Json::from_u64(self.epoch)),
            ("sim_time_s".to_string(), Json::from_f64(self.sim_time_s)),
            ("ca".to_string(), Json::from_f64(self.ca)),
            ("cb".to_string(), Json::from_f64(self.cb)),
            ("t_real".to_string(), Json::from_f64(self.t_real)),
            ("t_measured".to_string(), Json::from_f64(self.t_measured)),
            ("tj".to_string(), Json::from_f64(self.tj)),
            (
                "valve_cmd_pct".to_string(),
                Json::from_f64(self.valve_cmd_pct),
            ),
            ("pid_sp".to_string(), Json::from_f64(self.pid_sp)),
            (
                "stiffness_warning".to_string(),
                Json::Bool(self.stiffness_warning),
            ),
            (
                "batch_phase".to_string(),
                self.batch_phase
                    .as_ref()
                    .map_or(Json::Null, |p| p.to_json()),
            ),
        ];

        if let Some(ref axial) = self.axial_ca {
            let items = axial.iter().map(|&v| Json::from_f64(v)).collect();
            fields.push(("axial_ca".to_string(), Json::Arr(items)));
        } else {
            fields.push(("axial_ca".to_string(), Json::Null));
        }

        if let Some(ref axial) = self.axial_t {
            let items = axial.iter().map(|&v| Json::from_f64(v)).collect();
            fields.push(("axial_t".to_string(), Json::Arr(items)));
        } else {
            fields.push(("axial_t".to_string(), Json::Null));
        }

        Json::Obj(fields)
    }
}

impl FromJson for TelemetrySample {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let seq_id = get_u64(obj, "seq_id")?;
        let epoch = get_u64(obj, "epoch")?;
        let sim_time_s = get_f64(obj, "sim_time_s")?;
        let ca = get_f64(obj, "ca")?;
        let cb = get_f64(obj, "cb")?;
        let t_real = get_f64(obj, "t_real")?;
        let t_measured = get_f64(obj, "t_measured")?;
        let tj = get_f64(obj, "tj")?;
        let valve_cmd_pct = get_f64(obj, "valve_cmd_pct")?;
        let pid_sp = get_f64(obj, "pid_sp")?;
        let stiffness_warning = get_bool(obj, "stiffness_warning")?;

        let batch_phase = match opt_field(obj, "batch_phase") {
            None | Some(Json::Null) => None,
            Some(j) => Some(BatchPhaseDto::from_json(j)?),
        };

        let axial_ca = get_opt_f64_vec(obj, "axial_ca")?;
        let axial_t = get_opt_f64_vec(obj, "axial_t")?;

        Ok(TelemetrySample {
            seq_id,
            epoch,
            sim_time_s,
            ca,
            cb,
            t_real,
            t_measured,
            tj,
            valve_cmd_pct,
            pid_sp,
            stiffness_warning,
            batch_phase,
            axial_ca,
            axial_t,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomSnapshot {
    pub room_id: String,
    pub reactor_type: ReactorType,
    pub guest_policy: GuestAccessPolicy,
    pub batch_phase: Option<BatchPhaseDto>,
    pub epoch: u64,
    pub latest_seq_id: u64,
    pub sim_time_s: f64,
    pub speed: SimSpeed,
    pub pid_auto: bool,
    pub pid_sp_k: f64,
    pub kp: f64,
    pub ti: f64,
    pub td: f64,
    pub f: f64,
    pub ca0: f64,
    pub cb0: f64,
    pub t0: f64,
    pub tj0: f64,
    pub latest_sample: TelemetrySample,
    pub active_users: Vec<ActiveUserDto>,
    pub recent_events: Vec<RoomEvent>,
}

impl ToJson for RoomSnapshot {
    fn to_json(&self) -> Json {
        let users_arr = Json::Arr(self.active_users.iter().map(|u| u.to_json()).collect());
        let events_arr = Json::Arr(self.recent_events.iter().map(|e| e.to_json()).collect());
        Json::Obj(vec![
            ("room_id".to_string(), Json::string(&self.room_id)),
            ("reactor_type".to_string(), self.reactor_type.to_json()),
            ("guest_policy".to_string(), self.guest_policy.to_json()),
            (
                "batch_phase".to_string(),
                self.batch_phase
                    .as_ref()
                    .map_or(Json::Null, |p| p.to_json()),
            ),
            ("epoch".to_string(), Json::from_u64(self.epoch)),
            (
                "latest_seq_id".to_string(),
                Json::from_u64(self.latest_seq_id),
            ),
            ("sim_time_s".to_string(), Json::from_f64(self.sim_time_s)),
            ("speed".to_string(), self.speed.to_json()),
            ("pid_auto".to_string(), Json::Bool(self.pid_auto)),
            ("pid_sp_k".to_string(), Json::from_f64(self.pid_sp_k)),
            ("kp".to_string(), Json::from_f64(self.kp)),
            ("ti".to_string(), Json::from_f64(self.ti)),
            ("td".to_string(), Json::from_f64(self.td)),
            ("f".to_string(), Json::from_f64(self.f)),
            ("ca0".to_string(), Json::from_f64(self.ca0)),
            ("cb0".to_string(), Json::from_f64(self.cb0)),
            ("t0".to_string(), Json::from_f64(self.t0)),
            ("tj0".to_string(), Json::from_f64(self.tj0)),
            ("latest_sample".to_string(), self.latest_sample.to_json()),
            ("active_users".to_string(), users_arr),
            ("recent_events".to_string(), events_arr),
        ])
    }
}

impl FromJson for RoomSnapshot {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let room_id = get_str(obj, "room_id")?;
        let reactor_type = ReactorType::from_json(field(obj, "reactor_type")?)?;
        let guest_policy = match opt_field(obj, "guest_policy") {
            None | Some(Json::Null) => GuestAccessPolicy::EditorOrViewer,
            Some(j) => GuestAccessPolicy::from_json(j)?,
        };
        let batch_phase = match opt_field(obj, "batch_phase") {
            None | Some(Json::Null) => None,
            Some(j) => Some(BatchPhaseDto::from_json(j)?),
        };
        let epoch = get_u64(obj, "epoch")?;
        let latest_seq_id = get_u64(obj, "latest_seq_id")?;
        let sim_time_s = get_f64(obj, "sim_time_s")?;
        let speed = SimSpeed::from_json(field(obj, "speed")?)?;
        let pid_auto = get_bool(obj, "pid_auto")?;
        let pid_sp_k = get_f64(obj, "pid_sp_k")?;
        let kp = get_f64(obj, "kp")?;
        let ti = get_f64(obj, "ti")?;
        let td = get_f64(obj, "td")?;
        let f = get_f64(obj, "f")?;
        let ca0 = get_f64(obj, "ca0")?;
        let cb0 = get_f64(obj, "cb0")?;
        let t0 = get_f64(obj, "t0")?;
        let tj0 = get_f64(obj, "tj0")?;
        let latest_sample = TelemetrySample::from_json(field(obj, "latest_sample")?)?;

        let active_users = match field(obj, "active_users")? {
            Json::Arr(arr) => arr
                .iter()
                .map(ActiveUserDto::from_json)
                .collect::<Result<Vec<_>, _>>()?,
            _ => {
                return Err(ProtocolError::InvalidFieldType(
                    "active_users debe ser un arreglo".to_string(),
                ));
            }
        };

        let mut recent_events = Vec::new();
        if let Some(json_val) = opt_field(obj, "recent_events") {
            match json_val {
                Json::Null => {}
                Json::Arr(arr) => {
                    for item in arr {
                        recent_events.push(RoomEvent::from_json(item)?);
                    }
                }
                _ => {
                    return Err(ProtocolError::InvalidFieldType(
                        "recent_events debe ser un array".to_string(),
                    ));
                }
            }
        }

        Ok(RoomSnapshot {
            room_id,
            reactor_type,
            guest_policy,
            batch_phase,
            epoch,
            latest_seq_id,
            sim_time_s,
            speed,
            pid_auto,
            pid_sp_k,
            kp,
            ti,
            td,
            f,
            ca0,
            cb0,
            t0,
            tj0,
            latest_sample,
            active_users,
            recent_events,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JoinRoomResponse {
    pub snapshot: RoomSnapshot,
    pub assigned_user_name: String,
    pub assigned_access: AccessMode,
}

impl ToJson for JoinRoomResponse {
    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("snapshot".to_string(), self.snapshot.to_json()),
            (
                "assigned_user_name".to_string(),
                Json::string(&self.assigned_user_name),
            ),
            (
                "assigned_access".to_string(),
                self.assigned_access.to_json(),
            ),
        ])
    }
}

impl FromJson for JoinRoomResponse {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let snapshot = RoomSnapshot::from_json(field(obj, "snapshot")?)?;
        let assigned_user_name = get_opt_str(obj, "assigned_user_name")?.unwrap_or_default();
        let assigned_access = match opt_field(obj, "assigned_access") {
            None | Some(Json::Null) => AccessMode::Editor,
            Some(j) => AccessMode::from_json(j)?,
        };
        Ok(JoinRoomResponse {
            snapshot,
            assigned_user_name,
            assigned_access,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomControlState {
    pub pid_auto: bool,
    pub pid_sp_k: f64,
    pub valve_cmd_pct: f64,
    pub kp: f64,
    pub ti: f64,
    pub td: f64,
    pub flow_a: f64,
    pub flow_b: f64,
    pub f: f64,
    pub ca0: f64,
    pub cb0: f64,
    pub t0: f64,
    pub tj0: f64,
    pub batch_phase: Option<BatchPhaseDto>,
    pub t_real: f64,
    pub t_measured: f64,
    pub ca: f64,
    pub cb: f64,
    pub tj: f64,
    pub stiffness_warning: bool,
}

impl ToJson for RoomControlState {
    fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("pid_auto".to_string(), Json::Bool(self.pid_auto)),
            ("pid_sp_k".to_string(), Json::from_f64(self.pid_sp_k)),
            (
                "valve_cmd_pct".to_string(),
                Json::from_f64(self.valve_cmd_pct),
            ),
            ("kp".to_string(), Json::from_f64(self.kp)),
            ("ti".to_string(), Json::from_f64(self.ti)),
            ("td".to_string(), Json::from_f64(self.td)),
            ("flow_a".to_string(), Json::from_f64(self.flow_a)),
            ("flow_b".to_string(), Json::from_f64(self.flow_b)),
            ("f".to_string(), Json::from_f64(self.f)),
            ("ca0".to_string(), Json::from_f64(self.ca0)),
            ("cb0".to_string(), Json::from_f64(self.cb0)),
            ("t0".to_string(), Json::from_f64(self.t0)),
            ("tj0".to_string(), Json::from_f64(self.tj0)),
            (
                "batch_phase".to_string(),
                self.batch_phase
                    .as_ref()
                    .map_or(Json::Null, |p| p.to_json()),
            ),
            ("t_real".to_string(), Json::from_f64(self.t_real)),
            ("t_measured".to_string(), Json::from_f64(self.t_measured)),
            ("ca".to_string(), Json::from_f64(self.ca)),
            ("cb".to_string(), Json::from_f64(self.cb)),
            ("tj".to_string(), Json::from_f64(self.tj)),
            (
                "stiffness_warning".to_string(),
                Json::Bool(self.stiffness_warning),
            ),
        ])
    }
}

impl FromJson for RoomControlState {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let pid_auto = get_bool(obj, "pid_auto")?;
        let pid_sp_k = get_f64(obj, "pid_sp_k")?;
        let valve_cmd_pct = get_f64(obj, "valve_cmd_pct")?;
        let kp = get_f64(obj, "kp")?;
        let ti = get_f64(obj, "ti")?;
        let td = get_f64(obj, "td")?;
        let flow_a = get_f64(obj, "flow_a")?;
        let flow_b = get_f64(obj, "flow_b")?;
        let f = get_f64(obj, "f")?;
        let ca0 = get_f64(obj, "ca0")?;
        let cb0 = get_f64(obj, "cb0")?;
        let t0 = get_f64(obj, "t0")?;
        let tj0 = get_f64(obj, "tj0")?;
        let batch_phase = match opt_field(obj, "batch_phase") {
            None | Some(Json::Null) => None,
            Some(j) => Some(BatchPhaseDto::from_json(j)?),
        };
        let t_real = get_f64(obj, "t_real")?;
        let t_measured = get_f64(obj, "t_measured")?;
        let ca = get_f64(obj, "ca")?;
        let cb = get_f64(obj, "cb")?;
        let tj = get_f64(obj, "tj")?;
        let stiffness_warning = get_bool(obj, "stiffness_warning")?;

        Ok(RoomControlState {
            pid_auto,
            pid_sp_k,
            valve_cmd_pct,
            kp,
            ti,
            td,
            flow_a,
            flow_b,
            f,
            ca0,
            cb0,
            t0,
            tj0,
            batch_phase,
            t_real,
            t_measured,
            ca,
            cb,
            tj,
            stiffness_warning,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TelemetryResponse {
    pub epoch: u64,
    pub speed: SimSpeed,
    pub rewound_to_sim_time_s: Option<f64>,
    pub samples: Vec<TelemetrySample>,
    pub snapshot: Option<RoomSnapshot>,
    pub control_state: Option<RoomControlState>,
    pub active_users: Vec<ActiveUserDto>,
    pub recent_events: Vec<RoomEvent>,
}

impl ToJson for TelemetryResponse {
    fn to_json(&self) -> Json {
        let samples_arr = Json::Arr(self.samples.iter().map(|s| s.to_json()).collect());
        let users_arr = Json::Arr(self.active_users.iter().map(|u| u.to_json()).collect());
        let events_arr = Json::Arr(self.recent_events.iter().map(|e| e.to_json()).collect());

        let fields = vec![
            ("epoch".to_string(), Json::from_u64(self.epoch)),
            ("speed".to_string(), self.speed.to_json()),
            (
                "rewound_to_sim_time_s".to_string(),
                self.rewound_to_sim_time_s
                    .map_or(Json::Null, Json::from_f64),
            ),
            ("samples".to_string(), samples_arr),
            (
                "snapshot".to_string(),
                self.snapshot.as_ref().map_or(Json::Null, |s| s.to_json()),
            ),
            (
                "control_state".to_string(),
                self.control_state
                    .as_ref()
                    .map_or(Json::Null, |c| c.to_json()),
            ),
            ("active_users".to_string(), users_arr),
            ("recent_events".to_string(), events_arr),
        ];

        Json::Obj(fields)
    }
}

impl FromJson for TelemetryResponse {
    fn from_json(json: &Json) -> Result<Self, ProtocolError> {
        let obj = as_object(json)?;
        let epoch = get_u64(obj, "epoch")?;
        let speed = SimSpeed::from_json(field(obj, "speed")?)?;
        let rewound_to_sim_time_s = get_opt_f64(obj, "rewound_to_sim_time_s")?;

        let samples = match field(obj, "samples")? {
            Json::Arr(arr) => arr
                .iter()
                .map(TelemetrySample::from_json)
                .collect::<Result<Vec<_>, _>>()?,
            _ => {
                return Err(ProtocolError::InvalidFieldType(
                    "samples debe ser un arreglo".to_string(),
                ));
            }
        };

        let snapshot = match opt_field(obj, "snapshot") {
            None | Some(Json::Null) => None,
            Some(j) => Some(RoomSnapshot::from_json(j)?),
        };

        let control_state = match opt_field(obj, "control_state") {
            None | Some(Json::Null) => None,
            Some(j) => Some(RoomControlState::from_json(j)?),
        };

        let active_users = match field(obj, "active_users")? {
            Json::Arr(arr) => arr
                .iter()
                .map(ActiveUserDto::from_json)
                .collect::<Result<Vec<_>, _>>()?,
            _ => {
                return Err(ProtocolError::InvalidFieldType(
                    "active_users debe ser un arreglo".to_string(),
                ));
            }
        };

        let mut recent_events = Vec::new();
        if let Some(json_val) = opt_field(obj, "recent_events") {
            match json_val {
                Json::Null => {}
                Json::Arr(arr) => {
                    for item in arr {
                        recent_events.push(RoomEvent::from_json(item)?);
                    }
                }
                _ => {
                    return Err(ProtocolError::InvalidFieldType(
                        "recent_events debe ser un array".to_string(),
                    ));
                }
            }
        }

        Ok(TelemetryResponse {
            epoch,
            speed,
            rewound_to_sim_time_s,
            samples,
            snapshot,
            control_state,
            active_users,
            recent_events,
        })
    }
}
