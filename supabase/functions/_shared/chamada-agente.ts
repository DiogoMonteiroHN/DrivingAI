// O agente da ElevenLabs da conversa por voz (docs/CHAMADA.md, 3.1), um por língua. A configuração
// vive aqui e não no painel deles: `aplicar_agente` manda-a inteira, também para repor o que lá
// tenha sido mudado à mão. O teste compara-a campo a campo.
// O agente só ouve, fala e marca a vez: o que se diz vem todo de `chamada-modelo`.

import { FRASES } from "./chamada-frases.ts";
import {
  CABECALHO_CONVERSA, CABECALHO_LINGUA, type ConfigServidor, ESPECIALISTAS, ESPERA, ETIQUETA, GRUPO_VOZ, type Lingua,
} from "./chamada-tipos.ts";

type DaLingua = {
  /** O código da língua na ElevenLabs. */
  codigo: string;
  /** Dita se a resposta tardar 2,5 s. */
  espera: string;
  /** Palavras de corridas que o reconhecimento de voz costuma trocar por outras. */
  corridas: string[];
  /** O que diz quem só está a ouvir: não interrompe o engenheiro. "Sim" e "não" são respostas, e
   *  ficam de fora. */
  a_ouvir: string[];
};

/** Só entram as línguas com o código confirmado; as outras juntam-se aqui quando abrirem. */
const POR_LINGUA: Partial<Record<Lingua, DaLingua>> = {
  "pt-PT": {
    codigo: "pt",
    espera: ESPERA["pt-PT"],
    corridas: [
      "melhorar", "ganhar tempo", "perder tempo", "volta", "melhor volta", "volta de qualificação", "curva", "reta", "setor", "chicane",
      "travagem", "travar mais tarde", "travar mais cedo", "travões", "acelerador", "a fundo", "trajetória", "corretor", "aderência",
      "pneus", "macios", "médios", "duros", "intermédios", "desgaste", "subviragem", "sobreviragem", "traseira", "frente",
      "asa", "diferencial", "suspensão", "setup", "boxes", "paragem", "combustível", "penalização", "safety car",
    ],
    a_ouvir: ["ok", "okay", "pois", "hum", "hum hum", "aham", "certo", "claro"],
  },
};

/** Já se sabe configurar o agente desta língua, e as vozes dela estão escolhidas? */
export function podeConfigurar(lingua: Lingua, config: ConfigServidor): boolean {
  return POR_LINGUA[lingua] !== undefined && config.vozes[lingua] !== undefined;
}

/** O corpo que cria ou muda o agente. `base` = SUPABASE_URL + "/functions/v1". */
export function configAgente(p: { lingua: Lingua; config: ConfigServidor; base: string }): Record<string, unknown> {
  const { lingua, config: c, base } = p;
  const l = POR_LINGUA[lingua];
  const vozes = c.vozes[lingua];
  if (!l || !vozes || !c.segredo_modelo_id || !c.webhook_id) throw new Error("agente por configurar");
  return {
    name: `LapsMate debrief ${lingua}`,
    conversation_config: {
      asr: { keywords: l.corridas },
      agent: {
        language: l.codigo,
        first_message: "",
        max_conversation_duration_message: FRASES[lingua].despedida.prazo,
        prompt: {
          prompt: "",
          llm: "custom-llm",
          temperature: null,
          custom_llm: {
            url: `${base}/chamada-modelo`,
            model_id: "lapsmate",
            api_type: "chat_completions",
            api_key: { secret_id: c.segredo_modelo_id },
            request_headers: {
              [CABECALHO_CONVERSA]: { variable_name: "system__conversation_id" },
              [CABECALHO_LINGUA]: lingua,
            },
          },
          // Nenhum outro modelo responde em vez do nosso: inventava números e mudava de língua.
          backup_llm_config: { preference: "disabled" },
          cascade_timeout_seconds: 10,
          enable_parallel_tool_calls: false,
          built_in_tools: {
            end_call: { type: "system", name: "end_call", description: "", params: { system_tool_type: "end_call" } },
          },
        },
      },
      turn: {
        turn_timeout: 25,
        // Quem abre é o engenheiro, o mais cedo que a ElevenLabs deixa: só aceita -1 ou
        // 1 a 300 s, e com outro valor recusa a configuração inteira (400).
        initial_wait_time: 1,
        interruption_ignore_terms: l.a_ouvir,
        // Só a nossa lista: a deles pode trazer o "sim".
        merge_with_default_ignore_terms: false,
        // Quem trata do silêncio é o nosso código (três vezes 25 s, mais o que se diz). Isto é só rede.
        silence_end_call_timeout: 150,
        speculative_turn: false,
        soft_timeout_config: {
          timeout_seconds: 2.5,
          message: l.espera,
          use_llm_generated_message: false,
          disable_until_first_user_message: true,
        },
      },
      tts: {
        model_id: c.modelo_voz,
        voice_id: vozes.engenheiro,
        supported_voices: ESPECIALISTAS.map((e) => ({ label: ETIQUETA[e], voice_id: vozes[GRUPO_VOZ[e]] })),
      },
      conversation: {
        text_only: false,
        // Mais um minuto do que o nosso prazo, para a despedida ser a nossa e não um corte a meio.
        max_duration_seconds: c.max_segundos + 60,
        client_events: [
          "conversation_initiation_metadata", "ping", "audio", "interruption", "user_transcript",
          "agent_response", "agent_response_correction", "agent_speaker",
        ],
      },
    },
    platform_settings: {
      // Sem um bilhete nosso não há conversa.
      auth: { enable_auth: true, shareable_token: null },
      call_limits: { agent_concurrency_limit: 1, bursting_enabled: false },
      queueing_config: { enabled: false },
      privacy: { record_voice: false, retention_days: 1 },
      // O browser não muda nada. Cada campo vai escrito: num PATCH, um objeto vazio podia deixar
      // ligado o que alguém tivesse ligado no painel deles.
      overrides: {
        conversation_config_override: {
          asr: { keywords: false },
          turn: { soft_timeout_config: { message: false, additional_soft_timeout_messages: false }, noisy_environment_message: false },
          tts: {
            model_id: false, voice_id: false, supported_voices: false, stability: false, speed: false,
            similarity_boost: false, clone_strength: false, gain_db: false, pronunciation_dictionary_locators: false,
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
      workspace_overrides: {
        webhooks: { post_call_webhook_id: c.webhook_id, events: ["transcript"], transcript_format: "json" },
      },
    },
  };
}
