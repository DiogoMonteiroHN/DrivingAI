import assert from "node:assert/strict";
import { test } from "node:test";
import { configAgente, podeConfigurar } from "./chamada-agente.ts";
import type { ConfigServidor } from "./chamada-tipos.ts";

// Ids e segredos inventados.
const CONFIG: ConfigServidor = {
  ligada: false, modelo: "modelo-sintetico", modelo_voz: "eleven_sintetica", max_segundos: 600, creditos_reserva: 6000, agentes: {},
  vozes: { "pt-PT": { engenheiro: "vozSintetica00", voz1: "vozSintetica01", voz2: "vozSintetica02", voz3: "vozSintetica03" } },
  webhook_id: "webhook_sintetico01", segredo_modelo_id: "secret_sintetico01",
  chave_elevenlabs: "chave_que_nunca_sai", segredo_modelo: "segredo_modelo_que_nunca_sai", segredo_webhook: "segredo_webhook_que_nunca_sai",
};
const base = "https://projeto.example/functions/v1";
const config = (c: Partial<ConfigServidor> = {}) => configAgente({ lingua: "pt-PT", config: { ...CONFIG, ...c }, base });

test("a configuração inteira, campo a campo (mudar qualquer um falha aqui)", () => {
  assert.deepStrictEqual(config(), {
    name: "LapsMate debrief pt-PT",
    conversation_config: {
      asr: {
        keywords: [
          "melhorar", "ganhar tempo", "perder tempo", "volta", "melhor volta", "volta de qualificação", "curva", "reta", "setor", "chicane",
          "travagem", "travar mais tarde", "travar mais cedo", "travões", "acelerador", "a fundo", "trajetória", "corretor", "aderência",
          "pneus", "macios", "médios", "duros", "intermédios", "desgaste", "subviragem", "sobreviragem", "traseira", "frente",
          "asa", "diferencial", "suspensão", "setup", "boxes", "paragem", "combustível", "penalização", "safety car",
        ],
      },
      agent: {
        language: "pt",
        first_message: "",
        max_conversation_duration_message: "O nosso tempo acabou. As decisões ficam no debrief.",
        prompt: {
          prompt: "",
          llm: "custom-llm",
          temperature: null,
          custom_llm: {
            url: "https://projeto.example/functions/v1/chamada-modelo",
            model_id: "lapsmate",
            api_type: "chat_completions",
            api_key: { secret_id: "secret_sintetico01" },
            request_headers: { "x-lapsmate-conversa": { variable_name: "system__conversation_id" }, "x-lapsmate-lingua": "pt-PT" },
          },
          backup_llm_config: { preference: "disabled" },
          cascade_timeout_seconds: 10,
          enable_parallel_tool_calls: false,
          built_in_tools: { end_call: { type: "system", name: "end_call", description: "", params: { system_tool_type: "end_call" } } },
        },
      },
      turn: {
        turn_timeout: 25,
        initial_wait_time: 0.1,
        interruption_ignore_terms: ["ok", "okay", "pois", "hum", "hum hum", "aham", "certo", "claro"],
        merge_with_default_ignore_terms: false,
        silence_end_call_timeout: 150,
        speculative_turn: false,
        soft_timeout_config: { timeout_seconds: 2.5, message: "Deixa-me ver.", use_llm_generated_message: false, disable_until_first_user_message: true },
      },
      tts: {
        model_id: "eleven_sintetica",
        voice_id: "vozSintetica00",
        supported_voices: [
          { label: "Performance", voice_id: "vozSintetica01" },
          { label: "Spotter", voice_id: "vozSintetica03" },
          { label: "Diretor", voice_id: "vozSintetica03" },
          { label: "Pneus", voice_id: "vozSintetica02" },
          { label: "Energia", voice_id: "vozSintetica02" },
          { label: "Estratega", voice_id: "vozSintetica03" },
          { label: "Meteorologia", voice_id: "vozSintetica03" },
          { label: "Setup", voice_id: "vozSintetica01" },
          { label: "Sistemas", voice_id: "vozSintetica01" },
        ],
      },
      conversation: {
        text_only: false,
        max_duration_seconds: 660,
        client_events: ["conversation_initiation_metadata", "ping", "audio", "interruption", "user_transcript", "agent_response", "agent_response_correction", "agent_speaker"],
      },
    },
    platform_settings: {
      auth: { enable_auth: true, shareable_token: null },
      call_limits: { agent_concurrency_limit: 1, bursting_enabled: false },
      queueing_config: { enabled: false },
      privacy: { record_voice: false, retention_days: 1 },
      overrides: {
        conversation_config_override: {
          asr: { keywords: false },
          turn: { soft_timeout_config: { message: false, additional_soft_timeout_messages: false }, noisy_environment_message: false },
          tts: {
            model_id: false, voice_id: false, supported_voices: false, stability: false, speed: false, similarity_boost: false,
            clone_strength: false, gain_db: false, pronunciation_dictionary_locators: false,
          },
          conversation: { text_only: false, max_duration_seconds: false },
          agent: {
            first_message: false, language: false, max_conversation_duration_message: false,
            prompt: {
              prompt: false, llm: false, reasoning_effort: false, tool_ids: false, tool_ids_strict: false,
              native_mcp_server_ids: false, knowledge_base: false,
            },
          },
        },
        custom_llm_extra_body: false,
        enable_conversation_initiation_client_data_from_webhook: false,
        enable_starting_workflow_node_id_from_client: false,
        enable_procedure_ids_from_client: false,
      },
      workspace_overrides: { webhooks: { post_call_webhook_id: "webhook_sintetico01", events: ["transcript"], transcript_format: "json" } },
    },
  });
});

test("ouvir melhor: 25 a 40 palavras de corridas sem repetidas; um \"sim\" ou um \"não\" interrompem sempre", () => {
  const { asr, turn } = config().conversation_config as { asr: { keywords: string[] }; turn: { interruption_ignore_terms: string[]; initial_wait_time: number } };
  assert.ok(asr.keywords.length >= 25 && asr.keywords.length <= 40);
  for (const lista of [asr.keywords, turn.interruption_ignore_terms]) {
    assert.equal(new Set(lista.map((p) => p.toLowerCase())).size, lista.length);
    for (const p of lista) assert.ok(p === p.trim() && p.length >= 2 && p.split(" ").length <= 4, p);
  }
  // O limite deles por termo; e só palavras de quem está a ouvir, nunca uma resposta ou um pedido.
  for (const p of turn.interruption_ignore_terms) assert.ok(p.length <= 20 && !/sim|n[ãa]o|espera|para/i.test(p), p);
  assert.ok(turn.initial_wait_time > 0 && turn.initial_wait_time < 1);
});

test("nenhum segredo vai na configuração, só os ids", () => {
  assert.doesNotMatch(JSON.stringify(config()), /nunca_sai/);
});

test("a duração máxima e o modelo de voz seguem o Super Admin", () => {
  const c = config({ max_segundos: 120, modelo_voz: "eleven_outra" }) as { conversation_config: { conversation: { max_duration_seconds: number }; tts: { model_id: string } } };
  assert.equal(c.conversation_config.conversation.max_duration_seconds, 180);
  assert.equal(c.conversation_config.tts.model_id, "eleven_outra");
});

test("sem vozes, sem segredo, sem aviso ou numa língua por confirmar: não há configuração", () => {
  assert.throws(() => config({ vozes: {} }));
  assert.throws(() => config({ segredo_modelo_id: null }));
  assert.throws(() => config({ webhook_id: null }));
  assert.throws(() => configAgente({ lingua: "pt-BR", config: { ...CONFIG, vozes: { "pt-BR": CONFIG.vozes["pt-PT"] } }, base }));
  assert.equal(podeConfigurar("pt-PT", CONFIG), true);
  assert.equal(podeConfigurar("pt-PT", { ...CONFIG, vozes: {} }), false);
  assert.equal(podeConfigurar("en-GB", { ...CONFIG, vozes: { "en-GB": CONFIG.vozes["pt-PT"] } }), false);
});
