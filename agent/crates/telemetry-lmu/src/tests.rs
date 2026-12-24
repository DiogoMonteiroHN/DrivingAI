//! Testes com memórias de exemplo **sintéticas**, construídas a partir do formato publicado
//! da memória partilhada do LMU (nada aqui é uma gravação do jogo). ⚠️ Confirmam que o código
//! segue o formato; o jogo real (tempos, sinais, frequências) só se confirma com o LMU.

use drivingai_session::F1SessionTracker;
use drivingai_telemetry_f1::{Event, Packet, SessionKind};

use crate::layout::test_offsets::*;
use crate::layout::*;
use crate::translate::{Identity, session_type, weather};
use crate::{LmuSource, SourceState};

// --- Deslocamentos recalculados a partir da lista de campos (pack 4) ---

/// (nome, bytes do elemento, quantidade, alinhamento natural limitado a 4), pela ordem do
/// `InternalsPlugin.hpp` / `SharedMemoryInterface.hpp` do LMU (lista de campos tirada da
/// transcrição `pyLMUSharedMemory`; os ponteiros contam 8 bytes, por ser o jogo de 64 bits).
type Field = (&'static str, usize, usize, usize);

const WHEEL_FIELDS: &[Field] = &[
    ("mSuspensionDeflection", 8, 1, 4),
    ("mRideHeight", 8, 1, 4),
    ("mSuspForce", 8, 1, 4),
    ("mBrakeTemp", 8, 1, 4),
    ("mBrakePressure", 8, 1, 4),
    ("mRotation", 8, 1, 4),
    ("mLateralPatchVel", 8, 1, 4),
    ("mLongitudinalPatchVel", 8, 1, 4),
    ("mLateralGroundVel", 8, 1, 4),
    ("mLongitudinalGroundVel", 8, 1, 4),
    ("mCamber", 8, 1, 4),
    ("mLateralForce", 8, 1, 4),
    ("mLongitudinalForce", 8, 1, 4),
    ("mTireLoad", 8, 1, 4),
    ("mGripFract", 8, 1, 4),
    ("mPressure", 8, 1, 4),
    ("mTemperature", 8, 3, 4),
    ("mWear", 8, 1, 4),
    ("mTerrainName", 1, 16, 1),
    ("mSurfaceType", 1, 1, 1),
    ("mFlat", 1, 1, 1),
    ("mDetached", 1, 1, 1),
    ("mStaticUndeflectedRadius", 1, 1, 1),
    ("mVerticalTireDeflection", 8, 1, 4),
    ("mWheelYLocation", 8, 1, 4),
    ("mToe", 8, 1, 4),
    ("mTireCarcassTemperature", 8, 1, 4),
    ("mTireInnerLayerTemperature", 8, 3, 4),
    ("mOptimalTemp", 4, 1, 4),
    ("mCompoundIndex", 1, 1, 1),
    ("mCompoundType", 1, 1, 1),
    ("mExpansion", 1, 18, 1),
];

const TELEM_INFO_FIELDS: &[Field] = &[
    ("mID", 4, 1, 4),
    ("mDeltaTime", 8, 1, 4),
    ("mElapsedTime", 8, 1, 4),
    ("mLapNumber", 4, 1, 4),
    ("mLapStartET", 8, 1, 4),
    ("mVehicleName", 1, 64, 1),
    ("mTrackName", 1, 64, 1),
    ("mPos", 24, 1, 4),
    ("mLocalVel", 24, 1, 4),
    ("mLocalAccel", 24, 1, 4),
    ("mOri", 24, 3, 4),
    ("mLocalRot", 24, 1, 4),
    ("mLocalRotAccel", 24, 1, 4),
    ("mGear", 4, 1, 4),
    ("mEngineRPM", 8, 1, 4),
    ("mEngineWaterTemp", 8, 1, 4),
    ("mEngineOilTemp", 8, 1, 4),
    ("mClutchRPM", 8, 1, 4),
    ("mUnfilteredThrottle", 8, 1, 4),
    ("mUnfilteredBrake", 8, 1, 4),
    ("mUnfilteredSteering", 8, 1, 4),
    ("mUnfilteredClutch", 8, 1, 4),
    ("mFilteredThrottle", 8, 1, 4),
    ("mFilteredBrake", 8, 1, 4),
    ("mFilteredSteering", 8, 1, 4),
    ("mFilteredClutch", 8, 1, 4),
    ("mSteeringShaftTorque", 8, 1, 4),
    ("mFront3rdDeflection", 8, 1, 4),
    ("mRear3rdDeflection", 8, 1, 4),
    ("mFrontWingHeight", 8, 1, 4),
    ("mFrontRideHeight", 8, 1, 4),
    ("mRearRideHeight", 8, 1, 4),
    ("mDrag", 8, 1, 4),
    ("mFrontDownforce", 8, 1, 4),
    ("mRearDownforce", 8, 1, 4),
    ("mFuel", 8, 1, 4),
    ("mEngineMaxRPM", 8, 1, 4),
    ("mScheduledStops", 1, 1, 1),
    ("mOverheating", 1, 1, 1),
    ("mDetached", 1, 1, 1),
    ("mHeadlights", 1, 1, 1),
    ("mDentSeverity", 1, 8, 1),
    ("mLastImpactET", 8, 1, 4),
    ("mLastImpactMagnitude", 8, 1, 4),
    ("mLastImpactPos", 24, 1, 4),
    ("mEngineTorque", 8, 1, 4),
    ("mCurrentSector", 4, 1, 4),
    ("mSpeedLimiter", 1, 1, 1),
    ("mMaxGears", 1, 1, 1),
    ("mFrontTireCompoundIndex", 1, 1, 1),
    ("mRearTireCompoundIndex", 1, 1, 1),
    ("mFuelCapacity", 8, 1, 4),
    ("mFrontFlapActivated", 1, 1, 1),
    ("mRearFlapActivated", 1, 1, 1),
    ("mRearFlapLegalStatus", 1, 1, 1),
    ("mIgnitionStarter", 1, 1, 1),
    ("mFrontTireCompoundName", 1, 18, 1),
    ("mRearTireCompoundName", 1, 18, 1),
    ("mSpeedLimiterAvailable", 1, 1, 1),
    ("mAntiStallActivated", 1, 1, 1),
    ("mUnused", 1, 2, 1),
    ("mVisualSteeringWheelRange", 4, 1, 4),
    ("mRearBrakeBias", 8, 1, 4),
    ("mTurboBoostPressure", 8, 1, 4),
    ("mPhysicsToGraphicsOffset", 4, 3, 4),
    ("mPhysicalSteeringWheelRange", 4, 1, 4),
    ("mDeltaBest", 8, 1, 4),
    ("mBatteryChargeFraction", 8, 1, 4),
    ("mElectricBoostMotorTorque", 8, 1, 4),
    ("mElectricBoostMotorRPM", 8, 1, 4),
    ("mElectricBoostMotorTemperature", 8, 1, 4),
    ("mElectricBoostWaterTemperature", 8, 1, 4),
    ("mElectricBoostMotorState", 1, 1, 1),
    ("mLapInvalidated", 1, 1, 1),
    ("mABSActive", 1, 1, 1),
    ("mTCActive", 1, 1, 1),
    ("mSpeedLimiterActive", 1, 1, 1),
    ("mWiperState", 1, 1, 1),
    ("mTC", 1, 1, 1),
    ("mTCMax", 1, 1, 1),
    ("mTCSlip", 1, 1, 1),
    ("mTCSlipMax", 1, 1, 1),
    ("mTCCut", 1, 1, 1),
    ("mTCCutMax", 1, 1, 1),
    ("mABS", 1, 1, 1),
    ("mABSMax", 1, 1, 1),
    ("mMotorMap", 1, 1, 1),
    ("mMotorMapMax", 1, 1, 1),
    ("mMigration", 1, 1, 1),
    ("mMigrationMax", 1, 1, 1),
    ("mFrontAntiSway", 1, 1, 1),
    ("mFrontAntiSwayMax", 1, 1, 1),
    ("mRearAntiSway", 1, 1, 1),
    ("mRearAntiSwayMax", 1, 1, 1),
    ("mLiftAndCoastProgress", 1, 1, 1),
    ("mTrackLimitsSteps", 1, 1, 1),
    ("mRegen", 4, 1, 4),
    ("mStateOfCharge", 4, 1, 4),
    ("mVirtualEnergy", 4, 1, 4),
    ("mTimeGapCarAhead", 4, 1, 4),
    ("mTimeGapCarBehind", 4, 1, 4),
    ("mTimeGapPlaceAhead", 4, 1, 4),
    ("mTimeGapPlaceBehind", 4, 1, 4),
    ("mVehicleModel", 1, 30, 1),
    ("mVehicleClass", 1, 1, 1),
    ("mVehicleChampionship", 1, 1, 1),
    ("mExpansion", 1, 20, 1),
    ("mWheels", 260, 4, 4),
];

const VEHICLE_SCORING_FIELDS: &[Field] = &[
    ("mID", 4, 1, 4),
    ("mDriverName", 1, 32, 1),
    ("mVehicleName", 1, 64, 1),
    ("mTotalLaps", 2, 1, 2),
    ("mSector", 1, 1, 1),
    ("mFinishStatus", 1, 1, 1),
    ("mLapDist", 8, 1, 4),
    ("mPathLateral", 8, 1, 4),
    ("mTrackEdge", 8, 1, 4),
    ("mBestSector1", 8, 1, 4),
    ("mBestSector2", 8, 1, 4),
    ("mBestLapTime", 8, 1, 4),
    ("mLastSector1", 8, 1, 4),
    ("mLastSector2", 8, 1, 4),
    ("mLastLapTime", 8, 1, 4),
    ("mCurSector1", 8, 1, 4),
    ("mCurSector2", 8, 1, 4),
    ("mNumPitstops", 2, 1, 2),
    ("mNumPenalties", 2, 1, 2),
    ("mIsPlayer", 1, 1, 1),
    ("mControl", 1, 1, 1),
    ("mInPits", 1, 1, 1),
    ("mPlace", 1, 1, 1),
    ("mVehicleClass", 1, 32, 1),
    ("mTimeBehindNext", 8, 1, 4),
    ("mLapsBehindNext", 4, 1, 4),
    ("mTimeBehindLeader", 8, 1, 4),
    ("mLapsBehindLeader", 4, 1, 4),
    ("mLapStartET", 8, 1, 4),
    ("mPos", 24, 1, 4),
    ("mLocalVel", 24, 1, 4),
    ("mLocalAccel", 24, 1, 4),
    ("mOri", 24, 3, 4),
    ("mLocalRot", 24, 1, 4),
    ("mLocalRotAccel", 24, 1, 4),
    ("mHeadlights", 1, 1, 1),
    ("mPitState", 1, 1, 1),
    ("mServerScored", 1, 1, 1),
    ("mIndividualPhase", 1, 1, 1),
    ("mQualification", 4, 1, 4),
    ("mTimeIntoLap", 8, 1, 4),
    ("mEstimatedLapTime", 8, 1, 4),
    ("mPitGroup", 1, 24, 1),
    ("mFlag", 1, 1, 1),
    ("mUnderYellow", 1, 1, 1),
    ("mCountLapFlag", 1, 1, 1),
    ("mInGarageStall", 1, 1, 1),
    ("mUpgradePack", 1, 16, 1),
    ("mPitLapDist", 4, 1, 4),
    ("mBestLapSector1", 4, 1, 4),
    ("mBestLapSector2", 4, 1, 4),
    ("mSteamID", 8, 1, 4),
    ("mVehFilename", 1, 32, 1),
    ("mAttackMode", 2, 1, 2),
    ("mFuelFraction", 1, 1, 1),
    ("mDRSState", 1, 1, 1),
    ("mExpansion", 1, 4, 1),
];

const SCORING_INFO_FIELDS: &[Field] = &[
    ("mTrackName", 1, 64, 1),
    ("mSession", 4, 1, 4),
    ("mCurrentET", 8, 1, 4),
    ("mEndET", 8, 1, 4),
    ("mMaxLaps", 4, 1, 4),
    ("mLapDist", 8, 1, 4),
    ("mResultsStreamPointer", 8, 1, 4),
    ("mNumVehicles", 4, 1, 4),
    ("mGamePhase", 1, 1, 1),
    ("mYellowFlagState", 1, 1, 1),
    ("mSectorFlag", 1, 3, 1),
    ("mStartLight", 1, 1, 1),
    ("mNumRedLights", 1, 1, 1),
    ("mInRealtime", 1, 1, 1),
    ("mPlayerName", 1, 32, 1),
    ("mPlrFileName", 1, 64, 1),
    ("mDarkCloud", 8, 1, 4),
    ("mRaining", 8, 1, 4),
    ("mAmbientTemp", 8, 1, 4),
    ("mTrackTemp", 8, 1, 4),
    ("mWind", 24, 1, 4),
    ("mMinPathWetness", 8, 1, 4),
    ("mMaxPathWetness", 8, 1, 4),
    ("mGameMode", 1, 1, 1),
    ("mIsPasswordProtected", 1, 1, 1),
    ("mServerPort", 2, 1, 2),
    ("mServerPublicIP", 4, 1, 4),
    ("mMaxPlayers", 4, 1, 4),
    ("mServerName", 1, 32, 1),
    ("mStartET", 4, 1, 4),
    ("mAvgPathWetness", 8, 1, 4),
    ("mSessionTimeRemaining", 4, 1, 4),
    ("mTimeOfDay", 4, 1, 4),
    ("mIsFixedSetup", 1, 1, 1),
    ("mTrackGripLevel", 1, 1, 1),
    ("mCloudCoverage", 1, 1, 1),
    ("mTrackLimitsStepsPerPenalty", 1, 1, 1),
    ("mTrackLimitsStepsPerPoint", 1, 1, 1),
    ("mExpansion", 1, 187, 1),
    ("mVehiclePointer", 8, 1, 4),
];

const APP_STATE_FIELDS: &[Field] = &[
    ("mAppWindow", 8, 1, 4),
    ("mWidth", 4, 1, 4),
    ("mHeight", 4, 1, 4),
    ("mRefreshRate", 4, 1, 4),
    ("mWindowed", 4, 1, 4),
    ("mOptionsLocation", 1, 1, 1),
    ("mOptionsPage", 1, 31, 1),
    ("mExpansion", 1, 204, 1),
];

const GENERIC_FIELDS: &[Field] = &[
    ("events", 64, 1, 4),
    ("gameVersion", 4, 1, 4),
    ("FFBTorque", 4, 1, 4),
    ("appInfo", 260, 1, 4),
];

const PATH_FIELDS: &[Field] = &[
    ("userData", 1, 260, 1),
    ("customVariables", 1, 260, 1),
    ("stewardResults", 1, 260, 1),
    ("playerProfile", 1, 260, 1),
    ("pluginsFolder", 1, 260, 1),
];

const SCORING_DATA_FIELDS: &[Field] = &[
    ("scoringInfo", 548, 1, 4),
    ("scoringStreamSize", 1, 12, 1),
    ("vehScoringInfo", 584, 104, 4),
    ("scoringStream", 1, 65536, 1),
];

const TELEMETRY_DATA_FIELDS: &[Field] = &[
    ("activeVehicles", 1, 1, 1),
    ("playerVehicleIdx", 1, 1, 1),
    ("playerHasVehicle", 1, 1, 1),
    ("telemInfo", 1888, 104, 4),
];

/// Deslocamentos com `#pragma pack(4)`: cada campo alinha a min(alinhamento natural, 4).
fn layout(fields: &[Field]) -> (std::collections::HashMap<&'static str, usize>, usize) {
    let mut off: usize = 0;
    let mut out = std::collections::HashMap::new();
    for &(name, size, count, align) in fields {
        off = off.div_ceil(align) * align;
        out.insert(name, off);
        off += size * count;
    }
    (out, off.div_ceil(4) * 4)
}

#[test]
fn offsets_follow_the_published_field_order() {
    let (_, wheel) = layout(WHEEL_FIELDS);
    assert_eq!(wheel, 260);
    let (t, size) = layout(TELEM_INFO_FIELDS);
    assert_eq!(size, TELEM_INFO_SIZE);
    for (name, c) in [
        ("mID", TI_ID),
        ("mElapsedTime", TI_ELAPSED_TIME),
        ("mLapStartET", TI_LAP_START_ET),
        ("mTrackName", TI_TRACK_NAME),
        ("mPos", TI_POS),
        ("mLocalVel", TI_LOCAL_VEL),
        ("mGear", TI_GEAR),
        ("mEngineRPM", TI_ENGINE_RPM),
        ("mUnfilteredThrottle", TI_UNFILTERED_THROTTLE),
        ("mUnfilteredBrake", TI_UNFILTERED_BRAKE),
        ("mUnfilteredSteering", TI_UNFILTERED_STEERING),
        ("mLapInvalidated", TI_LAP_INVALIDATED),
        ("mVehicleModel", TI_VEHICLE_MODEL),
    ] {
        assert_eq!(t[name], c, "TelemInfoV01.{name}");
    }
    // Conferido com uma terceira fonte (deslocamentos citados pelo `lmu-rpm-leds`).
    assert_eq!(
        (
            t["mGear"],
            t["mEngineRPM"],
            t["mUnfilteredThrottle"],
            t["mEngineMaxRPM"]
        ),
        (352, 356, 388, 532)
    );
    let (v, size) = layout(VEHICLE_SCORING_FIELDS);
    assert_eq!(size, VEHICLE_SCORING_SIZE);
    for (name, c) in [
        ("mID", VS_ID),
        ("mTotalLaps", VS_TOTAL_LAPS),
        ("mFinishStatus", VS_FINISH_STATUS),
        ("mLapDist", VS_LAP_DIST),
        ("mLastLapTime", VS_LAST_LAP_TIME),
        ("mNumPitstops", VS_NUM_PITSTOPS),
        ("mIsPlayer", VS_IS_PLAYER),
        ("mInPits", VS_IN_PITS),
        ("mPlace", VS_PLACE),
        ("mPitState", VS_PIT_STATE),
        ("mCountLapFlag", VS_COUNT_LAP_FLAG),
    ] {
        assert_eq!(v[name], c, "VehicleScoringInfoV01.{name}");
    }
    let (s, size) = layout(SCORING_INFO_FIELDS);
    assert_eq!(size, SCORING_INFO_SIZE);
    for (name, c) in [
        ("mTrackName", SI_TRACK_NAME),
        ("mSession", SI_SESSION),
        ("mCurrentET", SI_CURRENT_ET),
        ("mMaxLaps", SI_MAX_LAPS),
        ("mLapDist", SI_LAP_DIST),
        ("mNumVehicles", SI_NUM_VEHICLES),
        ("mGamePhase", SI_GAME_PHASE),
        ("mInRealtime", SI_IN_REALTIME),
        ("mRaining", SI_RAINING),
        ("mAmbientTemp", SI_AMBIENT_TEMP),
        ("mTrackTemp", SI_TRACK_TEMP),
        ("mGameMode", SI_GAME_MODE),
        ("mAvgPathWetness", SI_AVG_PATH_WETNESS),
    ] {
        assert_eq!(s[name], c, "ScoringInfoV01.{name}");
    }
    let (_, app) = layout(APP_STATE_FIELDS);
    assert_eq!(app, 260);
    let (g, generic) = layout(GENERIC_FIELDS);
    assert_eq!((generic, g["gameVersion"]), (332, GEN_GAME_VERSION));
    let (_, paths) = layout(PATH_FIELDS);
    assert_eq!(paths, 1300);
    let (sd, scoring) = layout(SCORING_DATA_FIELDS);
    assert_eq!(SCORING_INFO, generic + paths + sd["scoringInfo"]);
    assert_eq!(VEHICLE_SCORING, SCORING_INFO + sd["vehScoringInfo"]);
    let (td, telemetry) = layout(TELEMETRY_DATA_FIELDS);
    assert_eq!(TELEMETRY, generic + paths + scoring);
    assert_eq!(
        (
            td["activeVehicles"],
            td["playerVehicleIdx"],
            td["playerHasVehicle"]
        ),
        (
            T_ACTIVE_VEHICLES,
            T_PLAYER_VEHICLE_IDX,
            T_PLAYER_HAS_VEHICLE
        )
    );
    assert_eq!(TELEM_INFO, TELEMETRY + td["telemInfo"]);
    assert_eq!(LAYOUT_SIZE, generic + paths + scoring + telemetry);
    assert_eq!(LAYOUT_SIZE, 324_820);
}

// --- Memória de exemplo (sintética) ---

const LEN: f64 = 13_626.0;
const TRACK: &str = "Circuit de la Sarthe";
const PLAYER_ID: i32 = 7;
const PLAYER_SLOT: usize = 2;
const PLAYER_ROW: usize = 1;

struct Mem {
    b: Vec<u8>,
    et: f64,
    /// Passo do relógio em cada `poll` (s): 50 Hz, o ritmo que chega ao pipeline.
    step: f64,
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}
fn put_text(b: &mut [u8], at: usize, len: usize, s: &str) {
    b[at..at + len].fill(0);
    put(b, at, s.as_bytes());
}

impl Mem {
    /// Um treino em Le Mans com 3 carros; o piloto é o 2.º na classificação e o 3.º na
    /// telemetria (índices diferentes de propósito).
    fn new() -> Self {
        let mut m = Self {
            b: vec![0; LAYOUT_SIZE],
            et: 100.0,
            step: 0.02,
        };
        let b = &mut m.b;
        put(b, GEN_GAME_VERSION, &1300i32.to_le_bytes());
        put(b, TELEMETRY + T_ACTIVE_VEHICLES, &[3]);
        put(b, TELEMETRY + T_PLAYER_VEHICLE_IDX, &[PLAYER_SLOT as u8]);
        put(b, TELEMETRY + T_PLAYER_HAS_VEHICLE, &[1]);
        put_text(b, SCORING_INFO + SI_TRACK_NAME, 64, TRACK);
        m.si_i32(SI_SESSION, 1);
        m.si_f64(SI_LAP_DIST, LEN);
        m.si_i32(SI_NUM_VEHICLES, 3);
        m.si_u8(SI_GAME_PHASE, PHASE_GREEN);
        m.si_u8(SI_IN_REALTIME, 1);
        m.si_f64(SI_AMBIENT_TEMP, 22.0);
        m.si_f64(SI_TRACK_TEMP, 31.0);
        for i in 0..3 {
            let id = if i == PLAYER_ROW {
                PLAYER_ID
            } else {
                20 + i as i32
            };
            m.vs_i32(i, VS_ID, id);
            m.vs_u8(i, VS_IS_PLAYER, u8::from(i == PLAYER_ROW));
            m.vs_u8(i, VS_COUNT_LAP_FLAG, COUNT_LAP_AND_TIME);
            m.vs_u8(i, VS_PLACE, i as u8 + 1);
            let slot = TELEM_INFO + i * TELEM_INFO_SIZE;
            let tid = if i == PLAYER_SLOT {
                PLAYER_ID
            } else {
                30 + i as i32
            };
            put(&mut m.b, slot + TI_ID, &tid.to_le_bytes());
            put_text(&mut m.b, slot + TI_TRACK_NAME, 64, TRACK);
        }
        let at = m.slot() + TI_VEHICLE_MODEL;
        put_text(&mut m.b, at, 30, "Ferrari 499P");
        m.set_time(100.0);
        m
    }
    fn slot(&self) -> usize {
        TELEM_INFO + PLAYER_SLOT * TELEM_INFO_SIZE
    }
    fn si_i32(&mut self, o: usize, v: i32) {
        put(&mut self.b, SCORING_INFO + o, &v.to_le_bytes());
    }
    fn si_f64(&mut self, o: usize, v: f64) {
        put(&mut self.b, SCORING_INFO + o, &v.to_le_bytes());
    }
    fn si_u8(&mut self, o: usize, v: u8) {
        put(&mut self.b, SCORING_INFO + o, &[v]);
    }
    fn vs_at(i: usize, o: usize) -> usize {
        VEHICLE_SCORING + i * VEHICLE_SCORING_SIZE + o
    }
    fn vs_i32(&mut self, i: usize, o: usize, v: i32) {
        put(&mut self.b, Self::vs_at(i, o), &v.to_le_bytes());
    }
    fn vs_u8(&mut self, i: usize, o: usize, v: u8) {
        put(&mut self.b, Self::vs_at(i, o), &[v]);
    }
    fn me_i16(&mut self, o: usize, v: i16) {
        put(&mut self.b, Self::vs_at(PLAYER_ROW, o), &v.to_le_bytes());
    }
    fn me_f64(&mut self, o: usize, v: f64) {
        put(&mut self.b, Self::vs_at(PLAYER_ROW, o), &v.to_le_bytes());
    }
    fn me_u8(&mut self, o: usize, v: u8) {
        self.vs_u8(PLAYER_ROW, o, v);
    }
    fn t_f64(&mut self, o: usize, v: f64) {
        let at = self.slot() + o;
        put(&mut self.b, at, &v.to_le_bytes());
    }
    fn t_i32(&mut self, o: usize, v: i32) {
        let at = self.slot() + o;
        put(&mut self.b, at, &v.to_le_bytes());
    }
    fn t_u8(&mut self, o: usize, v: u8) {
        let at = self.slot() + o;
        put(&mut self.b, at, &[v]);
    }
    /// Tempo da sessão: a pontuação e a telemetria no mesmo instante.
    fn set_time(&mut self, et: f64) {
        self.et = et;
        self.si_f64(SI_CURRENT_ET, et);
        self.t_f64(TI_ELAPSED_TIME, et);
    }
    fn tick(&mut self) {
        let et = self.et + self.step;
        self.set_time(et);
    }
    fn poll(&mut self, src: &mut LmuSource) -> Vec<Packet> {
        self.tick();
        src.poll_bytes(&self.b).packets
    }
}

fn lap_data(p: &[Packet]) -> drivingai_telemetry_f1::LapData {
    p.iter()
        .find_map(|p| match p {
            Packet::LapData(l) => Some(l.cars[0]),
            _ => None,
        })
        .expect("LapData")
}

fn car(p: &[Packet]) -> drivingai_telemetry_f1::CarTelemetry {
    p.iter()
        .find_map(|p| match p {
            Packet::CarTelemetry(c) => Some(c.cars[0]),
            _ => None,
        })
        .expect("CarTelemetry")
}

fn uid(p: &[Packet]) -> u64 {
    match &p[0] {
        Packet::Event(e) => e.header.session_uid,
        Packet::Session(s) => s.header.session_uid,
        Packet::Motion(m) => m.header.session_uid,
        Packet::CarTelemetry(c) => c.header.session_uid,
        Packet::LapData(l) => l.header.session_uid,
        _ => 0,
    }
}

fn events(p: &[Packet]) -> Vec<Event> {
    p.iter()
        .filter_map(|p| match p {
            Packet::Event(e) => Some(e.event),
            _ => None,
        })
        .collect()
}

#[test]
fn reads_a_sample() {
    let m = Mem::new();
    let s = Sample::parse(&m.b).unwrap();
    assert_eq!(s.game_version, 1300);
    assert_eq!(s.scoring.track_name, TRACK);
    assert_eq!(s.scoring.track_length_m, LEN);
    assert_eq!((s.player.id, s.telem.id), (PLAYER_ID, PLAYER_ID));
    assert_eq!(s.telem.vehicle_model, "Ferrari 499P");
    assert_eq!(
        Identity::of(&s),
        Identity {
            track: Some("pista:circuit_de_la_sarthe".into()),
            car: Some("carro:ferrari_499p".into()),
        }
    );
}

#[test]
fn short_or_garbage_memory_never_panics() {
    let m = Mem::new();
    for n in [0, 1, 100, SCORING_INFO, TELEMETRY, LAYOUT_SIZE - 1] {
        assert_eq!(
            Sample::parse(&m.b[..n]),
            Err(NoSample::Unsupported),
            "{n} bytes"
        );
    }
    // Lixo determinístico: nunca entra em pânico, nunca dá uma amostra válida por acaso.
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let mut b = vec![0u8; LAYOUT_SIZE];
    for _ in 0..20 {
        for v in b.iter_mut() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *v = x as u8;
        }
        assert!(Sample::parse(&b).is_err());
        let mut src = LmuSource::new();
        assert!(src.poll_bytes(&b).packets.is_empty());
    }
    // Índice do piloto fora dos limites, número de carros absurdo.
    let mut m2 = Mem::new();
    put(&mut m2.b, TELEMETRY + T_PLAYER_VEHICLE_IDX, &[200]);
    assert_eq!(Sample::parse(&m2.b), Err(NoSample::Waiting));
    let mut m3 = Mem::new();
    put(&mut m3.b, TELEMETRY + T_ACTIVE_VEHICLES, &[250]);
    assert_eq!(Sample::parse(&m3.b), Err(NoSample::Unsupported));
    let mut m4 = Mem::new();
    m4.si_i32(SI_NUM_VEHICLES, 105);
    assert_eq!(Sample::parse(&m4.b), Err(NoSample::Unsupported));
    // Texto sem NUL no fim do campo e números que não são finitos.
    let mut m5 = Mem::new();
    put(&mut m5.b, SCORING_INFO + SI_TRACK_NAME, &[b'a'; 64]);
    assert_eq!(Sample::parse(&m5.b), Err(NoSample::Unsupported));
    let mut m6 = Mem::new();
    m6.t_f64(TI_ENGINE_RPM, f64::NAN);
    assert_eq!(Sample::parse(&m6.b), Err(NoSample::Unsupported));
}

#[test]
fn waits_without_a_car_on_track() {
    let mut m = Mem::new();
    put(&mut m.b, TELEMETRY + T_PLAYER_HAS_VEHICLE, &[0]);
    let mut src = LmuSource::new();
    assert!(m.poll(&mut src).is_empty());
    assert_eq!(src.state(), SourceState::Waiting);
    let mut m = Mem::new();
    // A telemetria diz que há carro, mas nenhum carro da classificação é do piloto:
    // desacordo (não fica "à espera" para sempre com um formato deslocado).
    m.vs_u8(PLAYER_ROW, VS_IS_PLAYER, 0);
    assert_eq!(Sample::parse(&m.b), Err(NoSample::Mismatch));
    let mut src = LmuSource::new();
    assert!(src.poll_bytes(&m.b).packets.is_empty());
    assert_eq!(src.state(), SourceState::Waiting, "aberto, não fechado");
}

#[test]
fn leaving_without_a_car_still_ends_the_session() {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    let p = m.poll(&mut src);
    let before = uid(&p);
    put(&mut m.b, TELEMETRY + T_PLAYER_HAS_VEHICLE, &[0]);
    assert_eq!(events(&m.poll(&mut src)), vec![Event::SessionEnded]);
    assert!(m.poll(&mut src).is_empty(), "só uma vez");
    put(&mut m.b, TELEMETRY + T_PLAYER_HAS_VEHICLE, &[1]);
    let p = m.poll(&mut src);
    assert_ne!(uid(&p), before, "a saída seguinte é outra sessão");
}

#[test]
fn a_shifted_layout_is_never_read_as_telemetry() {
    // O mesmo conteúdo 4 bytes mais à frente (o tamanho de 324 824 que há quem conte): a
    // pontuação e a telemetria deixam de falar do mesmo carro e da mesma pista.
    let m = Mem::new();
    let mut shifted = vec![0u8; LAYOUT_SIZE];
    shifted[TELEMETRY + 4..].copy_from_slice(&m.b[TELEMETRY..LAYOUT_SIZE - 4]);
    shifted[..TELEMETRY].copy_from_slice(&m.b[..TELEMETRY]);
    assert!(Sample::parse(&shifted).is_err());
    let mut s2 = vec![0u8; LAYOUT_SIZE];
    s2[VEHICLE_SCORING + 4..].copy_from_slice(&m.b[VEHICLE_SCORING..LAYOUT_SIZE - 4]);
    s2[..VEHICLE_SCORING].copy_from_slice(&m.b[..VEHICLE_SCORING]);
    assert!(Sample::parse(&s2).is_err());
    // Se durar, o jogo passa a "versão que o LapsMate ainda não conhece".
    let mut src = LmuSource::new();
    let mut b = shifted;
    let mut et = 1.0f64;
    for _ in 0..300 {
        et += 0.01;
        put(&mut b, SCORING_INFO + SI_CURRENT_ET, &et.to_le_bytes());
        assert!(src.poll_bytes(&b).packets.is_empty());
    }
    assert_ne!(src.state(), SourceState::Live);
}

#[test]
fn a_brief_mismatch_is_skipped_not_fatal() {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    assert!(!m.poll(&mut src).is_empty());
    m.t_i32(TI_ID, 99);
    for _ in 0..5 {
        assert!(m.poll(&mut src).is_empty());
    }
    assert_eq!(src.state(), SourceState::Live);
    m.t_i32(TI_ID, PLAYER_ID);
    assert!(!m.poll(&mut src).is_empty());
}

#[test]
fn at_most_50_samples_per_second() {
    let mut m = Mem::new();
    m.step = 0.01;
    let mut src = LmuSource::new();
    let mut n = 0;
    for _ in 0..100 {
        // 100 Hz durante 1 s.
        if !m.poll(&mut src).is_empty() {
            n += 1;
        }
    }
    assert!((49..=51).contains(&n), "{n}");
}

#[test]
fn ignores_repeated_samples() {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    assert!(!m.poll(&mut src).is_empty());
    assert!(src.poll_bytes(&m.b).packets.is_empty());
    assert_eq!(src.state(), SourceState::Live);
}

#[test]
fn types_and_weather() {
    assert_eq!(SessionKind::from_f1(session_type(1)), SessionKind::Practice);
    assert_eq!(
        SessionKind::from_f1(session_type(5)),
        SessionKind::Qualifying
    );
    assert_eq!(SessionKind::from_f1(session_type(10)), SessionKind::Race);
    assert_eq!(session_type(99), 0);
    assert_eq!(weather(0.0, 0.0), 0);
    assert_eq!(weather(0.2, 0.0), 3);
    assert_eq!(weather(0.8, 0.0), 4);
    assert_eq!(weather(0.0, 0.3), 3);
    assert_eq!(weather(0.0, 0.7), 4);
}

#[test]
fn translates_inputs_position_and_session() {
    let mut m = Mem::new();
    m.t_f64(TI_LOCAL_VEL, 0.0);
    m.t_f64(TI_LOCAL_VEL + 16, -50.0); // 50 m/s = 180 km/h
    m.t_i32(TI_GEAR, -1);
    m.t_f64(TI_ENGINE_RPM, 8123.4);
    m.t_f64(TI_UNFILTERED_THROTTLE, 0.75);
    m.t_f64(TI_UNFILTERED_BRAKE, 1.5);
    m.t_f64(TI_UNFILTERED_STEERING, -0.25);
    m.t_f64(TI_POS, 12.5);
    m.t_f64(TI_POS + 8, 3.0);
    m.t_f64(TI_POS + 16, -400.0);
    m.si_f64(SI_RAINING, 0.3);
    let mut src = LmuSource::new();
    let p = m.poll(&mut src);
    let c = car(&p);
    assert_eq!(c.speed_kmh, 180);
    assert_eq!(c.gear, -1);
    assert_eq!(c.engine_rpm, 8123);
    assert_eq!((c.throttle, c.brake, c.steer), (0.75, 1.0, -0.25));
    let motion = p
        .iter()
        .find_map(|p| match p {
            Packet::Motion(mo) => Some(mo.cars[0].world_position),
            _ => None,
        })
        .unwrap();
    assert_eq!(motion, [12.5, 3.0, -400.0]);
    let s = p
        .iter()
        .find_map(|p| match p {
            Packet::Session(s) => Some(s.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(s.track_length_m, 13_626);
    assert_eq!(s.weather, 3);
    assert_eq!((s.air_temperature, s.track_temperature), (22, 31));
    assert_eq!(s.session_type, 1);
    assert_eq!(s.track_id, -1);
    assert_eq!(lap_data(&p).car_position, 2);
}

#[test]
fn distance_moves_with_speed_between_scoring_updates() {
    let mut m = Mem::new();
    m.t_f64(TI_LOCAL_VEL + 16, -60.0);
    m.me_f64(VS_LAP_DIST, 1000.0);
    let mut src = LmuSource::new();
    assert_eq!(lap_data(&m.poll(&mut src)).lap_distance_m, 1000.0);
    // A telemetria avança 0,1 s; a pontuação fica no instante anterior.
    let et = m.et;
    m.t_f64(TI_ELAPSED_TIME, et + 0.1);
    let d = lap_data(&src.poll_bytes(&m.b).packets).lap_distance_m;
    assert!((d - 1006.0).abs() < 0.01, "{d}");
    // Nova pontuação um pouco atrás da estimativa: a distância não recua.
    m.si_f64(SI_CURRENT_ET, et + 0.13);
    m.t_f64(TI_ELAPSED_TIME, et + 0.13);
    m.me_f64(VS_LAP_DIST, 1005.0);
    let d2 = lap_data(&src.poll_bytes(&m.b).packets).lap_distance_m;
    assert!(d2 >= d, "{d2} < {d}");
    // Antes da meta na 1.ª volta (distância negativa): desconhecida.
    m.me_f64(VS_LAP_DIST, -20.0);
    assert_eq!(lap_data(&m.poll(&mut src)).lap_distance_m, -1.0);
}

#[test]
fn pits() {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    m.me_u8(VS_IN_PITS, 1);
    let l = lap_data(&m.poll(&mut src));
    assert_eq!((l.pit_status, l.pit_lane_timer_active), (1, true));
    m.me_u8(VS_PIT_STATE, PIT_STOPPED);
    m.me_i16(VS_NUM_PITSTOPS, 1);
    let l = lap_data(&m.poll(&mut src));
    assert_eq!((l.pit_status, l.num_pit_stops), (2, 1));
}

#[test]
fn leaving_to_the_monitor_ends_the_session_and_going_back_is_a_new_one() {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    let p = m.poll(&mut src);
    let before = uid(&p);
    m.si_u8(SI_IN_REALTIME, 0);
    let p = m.poll(&mut src);
    assert_eq!(events(&p), vec![Event::SessionEnded]);
    assert_eq!(p.len(), 1, "fora de pista, nenhuma amostra");
    assert_eq!(src.state(), SourceState::Waiting);
    m.si_u8(SI_IN_REALTIME, 1);
    let p = m.poll(&mut src);
    assert_ne!(uid(&p), before);
}

#[test]
fn chequered_flag_once_and_finish() {
    let mut m = Mem::new();
    m.si_i32(SI_SESSION, 10);
    let mut src = LmuSource::new();
    assert!(events(&m.poll(&mut src)).is_empty());
    m.si_u8(SI_GAME_PHASE, PHASE_SESSION_OVER);
    assert_eq!(events(&m.poll(&mut src)), vec![Event::ChequeredFlag]);
    assert!(events(&m.poll(&mut src)).is_empty());
    assert_eq!(lap_data(&m.poll(&mut src)).result_status, 2);
    put(&mut m.b, Mem::vs_at(PLAYER_ROW, VS_FINISH_STATUS), &[1]);
    assert_eq!(lap_data(&m.poll(&mut src)).result_status, 3);
}

#[test]
fn full_course_yellow_and_formation() {
    let mut m = Mem::new();
    m.si_u8(SI_GAME_PHASE, PHASE_FULL_COURSE_YELLOW);
    let mut src = LmuSource::new();
    let sc = |p: &[Packet]| {
        p.iter().find_map(|p| match p {
            Packet::Session(s) => Some(s.safety_car_status),
            _ => None,
        })
    };
    assert_eq!(sc(&m.poll(&mut src)), Some(1));
}

/// Voltas simuladas a 100 Hz, com a pontuação a 5 Hz (sintético). O último tempo chega com
/// a pontuação que muda a volta.
fn drive(laps: &[(f64, bool)]) -> F1SessionTracker {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    let mut tracker = F1SessionTracker::new();
    let mut last = 0.0;
    for (k, &(secs, invalid)) in laps.iter().enumerate() {
        let start = m.et;
        m.t_f64(TI_LAP_START_ET, start);
        let frames = (secs * 100.0) as i32;
        m.t_f64(TI_LOCAL_VEL + 16, -(LEN / secs));
        for i in 0..frames {
            let et = start + f64::from(i) / 100.0;
            m.t_f64(TI_ELAPSED_TIME, et);
            if i % 20 == 0 {
                m.si_f64(SI_CURRENT_ET, et);
                m.me_f64(VS_LAP_DIST, (et - start) / secs * LEN);
                m.me_i16(VS_TOTAL_LAPS, k as i16);
                m.me_f64(VS_LAST_LAP_TIME, last);
                m.me_u8(
                    VS_COUNT_LAP_FLAG,
                    if invalid && i > frames / 2 {
                        0
                    } else {
                        COUNT_LAP_AND_TIME
                    },
                );
            }
            m.et = et;
            for p in src.poll_bytes(&m.b).packets {
                tracker.push(&p);
            }
        }
        last = secs;
        m.et = start + secs;
    }
    tracker
}

#[test]
fn laps_close_with_the_official_time() {
    let t = drive(&[(220.0, false), (218.5, false), (219.0, false)]);
    let laps = t.laps().laps();
    assert_eq!(laps.len(), 2);
    assert_eq!((laps[0].number, laps[0].time_ms), (1, 220_000));
    assert_eq!((laps[1].number, laps[1].time_ms), (2, 218_500));
    assert!(laps.iter().all(|l| l.valid && !l.time_estimated));
    assert_eq!(laps[0].track_length_m, LEN as f32);
}

#[test]
fn an_invalid_lap_does_not_count() {
    let t = drive(&[(220.0, false), (200.0, true), (219.0, false)]);
    let laps = t.laps().laps();
    assert!(laps[0].valid && !laps[1].valid);
    // Onde o jogo a anulou: a meio da volta (a pontuação chega de 0,2 em 0,2 s).
    assert_eq!(laps[0].invalidated_m, None);
    assert!(
        laps[1]
            .invalidated_m
            .is_some_and(|m| (m - LEN as f32 / 2.0).abs() < 25.0)
    );
    assert_eq!(t.laps().best_lap().unwrap().number, 1);
}

#[test]
fn a_lap_that_starts_invalid_is_told_so_even_at_full_speed() {
    // A volta 1 é anulada perto do fim e a 2 já começa anulada, a 320 km/h na meta: o jogo só
    // conta 1 s depois da pontuação que muda a volta (até 0,2 s atrasada).
    let v = 320.0 / 3.6;
    let secs = LEN / v;
    for fase in 0..10 {
        let mut m = Mem::new();
        let mut src = LmuSource::new();
        let mut tracker = F1SessionTracker::new();
        m.t_f64(TI_LOCAL_VEL + 16, -v);
        for i in 0..(secs * 50.0 * 2.1) as i32 {
            let et = f64::from(i) / 50.0;
            let volta = (et / secs).floor();
            m.t_f64(TI_ELAPSED_TIME, et);
            m.t_f64(TI_LAP_START_ET, volta * secs);
            if (i + fase) % 10 == 0 {
                m.si_f64(SI_CURRENT_ET, et);
                m.me_f64(VS_LAP_DIST, (et - volta * secs) * v);
                m.me_i16(VS_TOTAL_LAPS, volta as i16);
                m.me_f64(VS_LAST_LAP_TIME, volta * (secs + volta / 100.0));
                let conta = if et > secs * 0.9 {
                    0
                } else {
                    COUNT_LAP_AND_TIME
                };
                m.me_u8(VS_COUNT_LAP_FLAG, conta);
            }
            for p in src.poll_bytes(&m.b).packets {
                tracker.push(&p);
            }
        }
        let laps = tracker.laps().laps();
        assert_eq!(laps.len(), 2, "fase {fase}");
        assert!(
            laps[0]
                .invalidated_m
                .is_some_and(|m| (m - LEN as f32 * 0.9).abs() < 25.0)
        );
        assert_eq!(laps[1].invalidated_m, Some(0.0), "fase {fase}");
    }
}

#[test]
fn lap_invalidated_flag_from_lmu_1_3() {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    for _ in 0..60 {
        m.poll(&mut src);
    }
    m.t_u8(TI_LAP_INVALIDATED, 1);
    assert!(lap_data(&m.poll(&mut src)).current_lap_invalid);
}

#[test]
fn a_new_session_starts_from_zero() {
    let mut m = Mem::new();
    let mut src = LmuSource::new();
    m.me_i16(VS_TOTAL_LAPS, 4);
    let a = m.poll(&mut src);
    assert_eq!(lap_data(&a).current_lap_num, 5);
    m.si_i32(SI_SESSION, 5);
    m.me_i16(VS_TOTAL_LAPS, 0);
    let b = m.poll(&mut src);
    assert_ne!(uid(&a), uid(&b));
    assert_eq!(lap_data(&b).current_lap_num, 1);
}

#[test]
fn poll_without_lmu_is_closed() {
    let mut src = LmuSource::new();
    let p = src.poll();
    assert!(p.packets.is_empty());
    assert_eq!(src.state(), SourceState::Closed);
}

#[test]
fn game_ids() {
    assert_eq!(
        game_id("Circuit de la Sarthe").as_deref(),
        Some("circuit_de_la_sarthe")
    );
    assert_eq!(game_id("  ").as_deref(), None);
    assert_eq!(
        game_id("Porsche 963 #6:LM").as_deref(),
        Some("porsche_963_6lm")
    );
}

#[test]
fn track_conditions_without_wind() {
    use drivingai_telemetry_f1::Piso;
    let mut m = Mem::new();
    m.si_f64(SI_RAINING, 0.3);
    m.si_f64(SI_AVG_PATH_WETNESS, 0.2);
    let p = m.poll(&mut LmuSource::new());
    let a = p
        .iter()
        .find_map(|p| match p {
            Packet::Ambiente(a) => Some(*a),
            _ => None,
        })
        .expect("vai com a sessão");
    assert_eq!(a.session_uid, uid(&p));
    assert_eq!((a.pista_c, a.ar_c), (Some(31.0), Some(22.0)));
    assert_eq!((a.chuva, a.piso), (Some(true), Some(Piso::Molhado)));
    // O LMU publica `mWind` sem dizer a unidade: não se mostra.
    assert_eq!(a.vento_ms, None);
    assert_eq!(crate::ambiente::piso(0.0), Some(Piso::Seco));
    assert_eq!(crate::ambiente::piso(0.7), Some(Piso::MuitoMolhado));
}

/// Chuvisco: o jogo diz que chove, mesmo abaixo do que conta para a aderência. O ecrã nunca
/// diz "sem chuva" nem "pista seca" com chuva ou água.
#[test]
fn a_drizzle_is_rain_and_a_little_water_is_not_dry() {
    use drivingai_telemetry_f1::Piso;
    let ler = |chuva: f64, agua: f64| {
        let mut m = Mem::new();
        m.si_f64(SI_RAINING, chuva);
        m.si_f64(SI_AVG_PATH_WETNESS, agua);
        m.poll(&mut LmuSource::new())
            .iter()
            .find_map(|p| match p {
                Packet::Ambiente(a) => Some((a.chuva, a.piso)),
                _ => None,
            })
            .expect("vai com a sessão")
    };
    assert_eq!(ler(0.08, 0.14), (Some(true), Some(Piso::Humido)));
    assert_eq!(ler(0.0, 0.01), (Some(false), Some(Piso::Humido)));
    assert_eq!(ler(0.0, 0.0), (Some(false), Some(Piso::Seco)));
    // Valores impossíveis: não se diz nada.
    assert_eq!(ler(-0.5, -0.5), (None, None));
}
