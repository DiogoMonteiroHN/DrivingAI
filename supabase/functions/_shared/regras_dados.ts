// GERADO por scripts/regras.py a partir de rules/*.yaml — não editar à mão.
// Para mudar uma regra: editar o YAML e correr `python3 scripts/regras.py`.
import type { DadosRegras } from "./regras.ts";

export const REGRAS: DadosRegras = {
  "categorias": {
    "f1/2026": {
      "ano": 2026,
      "categoria": "f1",
      "confirmado": true,
      "data": "2026-06-25",
      "fonte": "https://api.fia.com/system/files/documents/fia_2026_f1_regulations_-_section_b_sporting_-_iss_07_-_2026-06-25.pdf",
      "limites_pista": {
        "artigo": "B1.8.6",
        "confirmado": true,
        "texto": "As linhas brancas são pista; as zebras não. Saíste se nenhuma parte do carro tocar na pista."
      },
      "nome": "FIA Formula 1 — Regulamento Desportivo 2026",
      "parc_ferme": {
        "ajustavel_pelo_piloto": [
          {
            "confirmado": false,
            "nota": "Repartição de travagem, no volante.",
            "parametro": "reparticao_travoes"
          },
          {
            "confirmado": false,
            "nota": "Diferencial, no volante.",
            "parametro": "diferencial"
          }
        ],
        "artigo": "B3.5.1",
        "avisar_antes_de": [
          "qualificacao_sprint",
          "qualificacao"
        ],
        "confirmado": true,
        "consequencia": {
          "artigo": "B3.5.3",
          "confirmado": true,
          "texto": "Mudar o setup fora do permitido obriga a partir das boxes."
        },
        "excecoes": [
          {
            "artigo": "Apêndice B2 3",
            "confirmado": true,
            "id": "mudanca_climatica",
            "parametros": [],
            "texto": "Com mudança das condições climáticas: só o arrefecimento do motor, da caixa e do piloto."
          },
          {
            "artigo": "B1.5.11",
            "confirmado": false,
            "id": "rain_hazard",
            "parametros": [],
            "texto": "Rain Hazard (probabilidade de chuva acima de 40 %, declarado até 2 h antes da Q/SQ): permite o trabalho do documento FIA-F1-DOC-080."
          }
        ],
        "outros_permitidos": [
          {
            "artigo": "Apêndice B2 1",
            "texto": "Sangrar os travões e rever as pastilhas."
          },
          {
            "artigo": "Apêndice B2",
            "confirmado": false,
            "texto": "Conforto do piloto (espelhos, cintos, pedais)."
          },
          {
            "artigo": "Apêndice B2",
            "confirmado": false,
            "texto": "Reparar danos de acidente."
          }
        ],
        "permitido": [
          {
            "artigo": "Apêndice B2 2.1",
            "confirmado": true,
            "nota": "Ângulo dos flaps da asa dianteira.",
            "parametro": "asa_frente"
          },
          {
            "artigo": "Apêndice B2 9.1, 9.2",
            "confirmado": true,
            "nota": "Pressões dos pneus e troca de rodas.",
            "parametro": "pressao_pneus"
          },
          {
            "artigo": "Apêndice B2 6.1",
            "confirmado": true,
            "parametro": "combustivel"
          }
        ],
        "sessoes": [
          "qualificacao_sprint",
          "sprint",
          "qualificacao",
          "corrida"
        ]
      },
      "velocidade_boxes_kmh": {
        "artigo": "B1.6.3a",
        "confirmado": true,
        "valor": 80
      },
      "versao": "Secção B, Issue 07"
    }
  },
  "jogos": {
    "f1-25": {
      "confirmado": false,
      "fonte": "https://help.ea.com/en/articles/f1/f1-25/car-setups-guide/",
      "jogo": "f1-25",
      "nome": "EA SPORTS F1 25",
      "parametros": [
        {
          "campo_udp": "m_frontWing",
          "grupo": "asa_frente",
          "id": "asa_frente"
        },
        {
          "campo_udp": "m_rearWing",
          "grupo": "asa_tras",
          "id": "asa_tras"
        },
        {
          "campo_udp": "m_onThrottle",
          "grupo": "diferencial",
          "id": "diferencial_acelerar"
        },
        {
          "campo_udp": "m_offThrottle",
          "grupo": "diferencial",
          "id": "diferencial_sem_acelerar"
        },
        {
          "campo_udp": "m_frontCamber",
          "grupo": "geometria",
          "id": "camber_frente"
        },
        {
          "campo_udp": "m_rearCamber",
          "grupo": "geometria",
          "id": "camber_tras"
        },
        {
          "campo_udp": "m_frontToe",
          "grupo": "geometria",
          "id": "convergencia_frente"
        },
        {
          "campo_udp": "m_rearToe",
          "grupo": "geometria",
          "id": "convergencia_tras"
        },
        {
          "campo_udp": "m_frontSuspension",
          "grupo": "suspensao",
          "id": "suspensao_frente"
        },
        {
          "campo_udp": "m_rearSuspension",
          "grupo": "suspensao",
          "id": "suspensao_tras"
        },
        {
          "campo_udp": "m_frontAntiRollBar",
          "grupo": "suspensao",
          "id": "barra_frente"
        },
        {
          "campo_udp": "m_rearAntiRollBar",
          "grupo": "suspensao",
          "id": "barra_tras"
        },
        {
          "campo_udp": "m_frontSuspensionHeight",
          "grupo": "suspensao",
          "id": "altura_frente"
        },
        {
          "campo_udp": "m_rearSuspensionHeight",
          "grupo": "suspensao",
          "id": "altura_tras"
        },
        {
          "campo_udp": "m_brakePressure",
          "grupo": "travoes",
          "id": "pressao_travoes"
        },
        {
          "campo_udp": "m_brakeBias",
          "grupo": "reparticao_travoes",
          "id": "reparticao_travoes"
        },
        {
          "campo_udp": "m_engineBraking",
          "grupo": "travao_motor",
          "id": "travao_motor"
        },
        {
          "campo_udp": "m_frontLeftTyrePressure",
          "grupo": "pressao_pneus",
          "id": "pressao_pneu_frente_esq"
        },
        {
          "campo_udp": "m_frontRightTyrePressure",
          "grupo": "pressao_pneus",
          "id": "pressao_pneu_frente_dir"
        },
        {
          "campo_udp": "m_rearLeftTyrePressure",
          "grupo": "pressao_pneus",
          "id": "pressao_pneu_tras_esq"
        },
        {
          "campo_udp": "m_rearRightTyrePressure",
          "grupo": "pressao_pneus",
          "id": "pressao_pneu_tras_dir"
        },
        {
          "campo_udp": "m_ballast",
          "grupo": "lastro",
          "id": "lastro"
        },
        {
          "campo_udp": "m_fuelLoad",
          "grupo": "combustivel",
          "id": "combustivel"
        }
      ],
      "parc_ferme": {
        "campo_udp": "m_parcFermeRules",
        "confirmado": false,
        "editavel": [
          "asa_frente",
          "diferencial"
        ],
        "infracao_udp": 49
      },
      "setup_fixo": {
        "confirmado": true,
        "fonte": "https://help.ea.com/en/articles/f1/f1-25/car-setups-guide/",
        "texto": "Ranked e alguns eventos do F1 World usam setups fixos."
      }
    }
  },
  "pistas": {
    "f1/2026/monaco": {
      "alteracoes_circuito": [
        {
          "confirmado": false,
          "curvas": [
            10,
            16
          ],
          "texto": "Zebras \"salsicha\" mais baixas nas T10 e T16."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "titulo": "Race Director's Competition Notes (GP do Mónaco 2026)",
          "url": "https://www.fia.com/documents/championships/fia-formula-one-world-championship-14/season/season-2026-2072"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 5
        }
      },
      "nome": "Mónaco",
      "pista": "monaco",
      "regresso_pista": [
        {
          "confirmado": false,
          "curvas": [
            10,
            11,
            12
          ],
          "texto": "Quem cortar a chicane das T10–T11 e ganhar posição devolve-a antes da T12."
        },
        {
          "confirmado": false,
          "curvas": [
            10,
            11
          ],
          "texto": "Escapatória das T10–T11: só se volta à pista com luz verde."
        }
      ],
      "velocidade_boxes_kmh": {
        "confirmado": false,
        "valor": 60
      }
    },
    "f1/2026/red_bull_ring": {
      "alteracoes_circuito": [
        {
          "confirmado": false,
          "curvas": [
            3,
            10
          ],
          "texto": "Zebras altas retiradas no ápice da T3 e da T10."
        },
        {
          "confirmado": false,
          "curvas": [],
          "texto": "Linhas da velocidade das boxes mudadas (cerca de 18 m na entrada e 23 m na saída)."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "titulo": "Race Director's Competition Notes (GP da Áustria 2026)",
          "url": "https://www.fia.com/documents/championships/fia-formula-one-world-championship-14/season/season-2026-2072"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 17
        }
      },
      "limites_pista": [
        {
          "confirmado": false,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 10,
          "onde": [
            "entrada",
            "saida"
          ],
          "texto": "Na T10, entrar ou sair fora dos limites apaga essa volta e a seguinte."
        }
      ],
      "nome": "Red Bull Ring (Áustria)",
      "pista": "red_bull_ring"
    },
    "f1/2026/yas_marina": {
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "titulo": "Race Director's Competition Notes",
          "url": "https://www.fia.com/system/files/decision-document/2026_abu_dhabi_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        },
        {
          "titulo": "Competition Notes — Pirelli Preview",
          "url": "https://www.fia.com/system/files/decision-document/2026_abu_dhabi_grand_prix_-_competition_notes_-_pirelli_preview.pdf"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 14
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 16,
          "onde": [
            "entrada",
            "saida"
          ],
          "texto": "Na T16, entrar ou sair fora dos limites apaga essa volta e a seguinte."
        }
      ],
      "nome": "Yas Marina (Abu Dhabi)",
      "pista": "yas_marina"
    }
  }
};
