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
    "f1/2026/albert_park": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            2
          ],
          "texto": "Linha branca e barreira realinhadas na saída da T2, do lado direito."
        },
        {
          "confirmado": true,
          "curvas": [
            6
          ],
          "texto": "Faixa de gravilha na saída da T6 trocada por relva."
        },
        {
          "confirmado": true,
          "curvas": [
            10
          ],
          "texto": "Saída da T10, lado esquerdo: linha branca realinhada; o betão atrás da zebra ia ser trocado por relva (a nota diz \"to be removed\")."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-03-07",
          "titulo": "Race Director's Competition Notes (GP da Austrália 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_australian_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 0
        }
      },
      "nome": "Albert Park (Austrália)",
      "pista": "albert_park"
    },
    "f1/2026/baku": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "texto": "Tiradas as zebras pintadas nos ápices."
        },
        {
          "confirmado": true,
          "texto": "Tiradas zebras pintadas (a nota não diz em que curvas)."
        },
        {
          "confirmado": true,
          "curvas": [
            1
          ],
          "texto": "Linha branca realinhada na saída da T1, lado direito."
        },
        {
          "confirmado": true,
          "curvas": [
            15
          ],
          "texto": "Linha branca mais larga no ápice da T15."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-09-26",
          "titulo": "Race Director's Competition Notes (GP do Azerbaijão 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_azerbaijan_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 20
        }
      },
      "nome": "Baku (Azerbaijão)",
      "pista": "baku"
    },
    "f1/2026/catalunya": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            1
          ],
          "texto": "Linha branca realinhada no ápice da T1; tirados os pinos no fim da escapatória da T1."
        },
        {
          "confirmado": true,
          "curvas": [
            8
          ],
          "texto": "Linha branca realinhada na saída da T8."
        },
        {
          "confirmado": true,
          "curvas": [
            13
          ],
          "texto": "T13, lado esquerdo: o asfalto depois da zona pintada de verde passou a gravilha."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-06-14",
          "titulo": "Race Director's Competition Notes (GP de Barcelona-Catalunha 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_barcelona-catalunya_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 4
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 14,
          "onde": [],
          "texto": "Na T14, sair dos limites apaga essa volta e a seguinte."
        }
      ],
      "nome": "Barcelona-Catalunha",
      "pista": "catalunya"
    },
    "f1/2026/cota": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            1,
            11
          ],
          "texto": "Zebras amarelas dos ápices da T1 e da T11 mais baixas."
        },
        {
          "confirmado": true,
          "curvas": [
            11
          ],
          "texto": "Tirada a pintura branca que imitava uma zebra na saída da T11."
        },
        {
          "confirmado": true,
          "curvas": [
            12,
            15,
            20
          ],
          "texto": "Linha branca mais larga na saída da T12, T15 e T20."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-10-24",
          "titulo": "Race Director's Competition Notes (GP dos Estados Unidos 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_united_states_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 15
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 20,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T20 pode apagar essa volta e a seguinte."
        }
      ],
      "nome": "Circuit of the Americas (EUA)",
      "pista": "cota"
    },
    "f1/2026/gilles_villeneuve": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            1
          ],
          "texto": "Zebra do ápice da T1 mais suave."
        },
        {
          "confirmado": true,
          "curvas": [
            14
          ],
          "texto": "Linha branca larga prolongada na saída da T14."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fim_de_semana": {
        "confirmado": true,
        "formato": "sprint"
      },
      "fontes": [
        {
          "data": "2026-05-21",
          "titulo": "Race Director's Competition Notes (GP do Canadá 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_canadian_grand_prix_-_race_directors_competition_notes_.pdf"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 6
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 13,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T13/T14 apaga essa volta e a seguinte."
        },
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 14,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T13/T14 apaga essa volta e a seguinte."
        }
      ],
      "nome": "Gilles Villeneuve (Canadá)",
      "pista": "gilles_villeneuve",
      "regresso_pista": [
        {
          "confirmado": true,
          "curvas": [
            1
          ],
          "texto": "Quem falhar a T1 e seguir em frente para a escapatória volta à pista pelo caminho marcado pela FIA."
        },
        {
          "confirmado": true,
          "curvas": [
            9
          ],
          "texto": "Quem falhar a T9 e passar todo à esquerda da zebra laranja do ápice fica à esquerda e só volta no fim da escapatória de asfalto."
        },
        {
          "confirmado": true,
          "curvas": [
            13
          ],
          "texto": "Quem falhar a T13 e passar todo à esquerda da zebra laranja fica à esquerda da linha laranja e só volta no fim da escapatória."
        }
      ]
    },
    "f1/2026/hermanos_rodriguez": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            9
          ],
          "texto": "Fim da zebra da T9, lado esquerdo, aplanado para facilitar o regresso."
        },
        {
          "confirmado": true,
          "curvas": [
            2,
            5
          ],
          "texto": "Linha branca mais larga nos ápices da T2 e da T5."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-11-01",
          "titulo": "Race Director's Competition Notes (GP da Cidade do México 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_mexico_city_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 19
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 17,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T17 pode apagar essa volta e a seguinte."
        }
      ],
      "nome": "Hermanos Rodríguez (México)",
      "pista": "hermanos_rodriguez",
      "regresso_pista": [
        {
          "confirmado": true,
          "curvas": [
            4,
            5
          ],
          "texto": "Quem falhar o ápice da T4 e passar a linha amarela da escapatória com as 4 rodas só volta depois da T5, pelo caminho de asfalto."
        },
        {
          "confirmado": true,
          "curvas": [
            11
          ],
          "texto": "Quem passar todo por trás da zebra do ápice da T11 volta pela direita do 1.º bloco de esferovite e pela esquerda do 2.º."
        }
      ]
    },
    "f1/2026/hungaroring": {
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-07-25",
          "titulo": "Race Director's Competition Notes (GP da Hungria 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_hungarian_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 9
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 14,
          "onde": [
            "saida"
          ],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na saída da T14 pode apagar essa volta e a seguinte."
        }
      ],
      "nome": "Hungaroring (Hungria)",
      "pista": "hungaroring"
    },
    "f1/2026/interlagos": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            1,
            4,
            12
          ],
          "texto": "Lado direito antes dos ápices da T1, T4 e T12: a relva com betão passou a betão."
        },
        {
          "confirmado": true,
          "curvas": [
            2,
            8,
            10
          ],
          "texto": "Zebras amarelas dos ápices da T2, T8 e T10 mais baixas."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-11-07",
          "titulo": "Race Director's Competition Notes (GP de São Paulo 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_sao_paulo_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 16
        }
      },
      "nome": "Interlagos (São Paulo)",
      "pista": "interlagos"
    },
    "f1/2026/las_vegas": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            4,
            5
          ],
          "texto": "Tiradas as zebras pintadas na saída da T4 e da T5, lado esquerdo."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-11-19",
          "titulo": "Race Director's Competition Notes (GP de Las Vegas 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_las_vegas_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 31
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 17,
          "onde": [
            "apice"
          ],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites no ápice da T17 apaga essa volta e a seguinte."
        }
      ],
      "nome": "Las Vegas (EUA)",
      "pista": "las_vegas"
    },
    "f1/2026/lusail": {
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-11-29",
          "titulo": "Race Director's Competition Notes (GP do Catar 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_qatar_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 32
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 16,
          "onde": [],
          "texto": "Na T16, sair dos limites apaga essa volta e a seguinte."
        }
      ],
      "nome": "Lusail (Catar)",
      "pista": "lusail"
    },
    "f1/2026/madring": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            17,
            18,
            19
          ],
          "texto": "Linhas brancas realinhadas na saída da T17 e no ápice da T18 e da T19."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-09-13",
          "titulo": "Race Director's Competition Notes (GP de Espanha 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_spanish_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 42
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 22,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T22 pode apagar essa volta e a seguinte."
        }
      ],
      "nome": "Madring (Madrid)",
      "pista": "madring",
      "regresso_pista": [
        {
          "confirmado": true,
          "curvas": [
            1,
            2
          ],
          "texto": "Quem falhar a T2 e passar à direita da linha amarela fica à direita do pino amarelo e volta no fim da escapatória, depois da T2."
        },
        {
          "confirmado": true,
          "curvas": [
            5,
            6
          ],
          "texto": "Quem falhar a T5A e passar à direita da linha amarela fica à direita do pino amarelo e volta no fim da escapatória, na T6."
        },
        {
          "confirmado": true,
          "curvas": [
            11
          ],
          "texto": "Quem usar a escapatória por dentro da T11 volta à pista pela esquerda do bloco de esferovite."
        }
      ]
    },
    "f1/2026/marina_bay": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            1,
            3,
            16,
            17,
            18
          ],
          "texto": "Tiradas as zebras laranja dos ápices da T1, T3, T16, T17 e T18."
        },
        {
          "confirmado": true,
          "curvas": [
            13,
            14
          ],
          "texto": "Linha branca realinhada na T13 (direita) e na T14 (esquerda)."
        },
        {
          "confirmado": true,
          "curvas": [
            3
          ],
          "texto": "Bloco de esferovite maior na escapatória da T3, lado direito."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fim_de_semana": {
        "confirmado": true,
        "formato": "sprint"
      },
      "fontes": [
        {
          "data": "2026-10-09",
          "titulo": "Race Director's Competition Notes (GP de Singapura 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_singapore_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 12
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 18,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T18 ou na T19 pode apagar essa volta e a seguinte."
        },
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 19,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T18 ou na T19 pode apagar essa volta e a seguinte."
        }
      ],
      "nome": "Marina Bay (Singapura)",
      "pista": "marina_bay",
      "regresso_pista": [
        {
          "confirmado": true,
          "curvas": [
            2,
            3
          ],
          "texto": "Quem falhar a T2 e passar todo à direita da zebra laranja fica à direita do bloco de esferovite e volta por fora da T3."
        }
      ]
    },
    "f1/2026/miami": {
      "ano": 2026,
      "categoria": "f1",
      "fim_de_semana": {
        "confirmado": true,
        "formato": "sprint"
      },
      "fontes": [
        {
          "data": "2026-05-02",
          "titulo": "Race Director's Competition Notes (GP de Miami 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_miami_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 30
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 19,
          "onde": [],
          "texto": "Na T19, sair dos limites apaga essa volta e a seguinte."
        }
      ],
      "nome": "Miami (EUA)",
      "pista": "miami"
    },
    "f1/2026/monaco": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            10,
            16
          ],
          "texto": "Zebras \"salsicha\" mais baixas nas T10 e T16."
        },
        {
          "confirmado": true,
          "curvas": [
            6,
            7,
            19
          ],
          "texto": "Zebras mais suaves: início da zebra da T6 (esquerda), zebra da entrada da T7 e fim da zebra da saída da T19 (direita)."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-06-06",
          "titulo": "Race Director's Competition Notes (GP do Mónaco 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_monaco_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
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
          "confirmado": true,
          "curvas": [
            10,
            11,
            12
          ],
          "texto": "Na corrida, quem cortar a chicane das T10–T11 e ganhar posição devolve-a antes da T12."
        },
        {
          "confirmado": true,
          "curvas": [
            10,
            11
          ],
          "texto": "Quem cortar a chicane das T10–T11 na volta de entrada nas boxes e ganhar posição com a paragem é reportado aos comissários."
        },
        {
          "confirmado": true,
          "curvas": [
            10,
            11
          ],
          "texto": "Escapatória das T10–T11: só se volta à pista com luz verde."
        }
      ],
      "velocidade_boxes_kmh": {
        "confirmado": true,
        "valor": 60
      }
    },
    "f1/2026/monza": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            1,
            4,
            8
          ],
          "texto": "Zebras negativas novas antes da T1 (esquerda), da T4 e da T8 (direita), a partir da placa dos 100 m."
        },
        {
          "confirmado": true,
          "curvas": [
            5
          ],
          "texto": "Início da gravilha da T5, lado esquerdo, passou a asfalto."
        },
        {
          "confirmado": true,
          "curvas": [
            9
          ],
          "texto": "Relva natural nova no ápice da T9, lado direito."
        },
        {
          "confirmado": true,
          "curvas": [],
          "texto": "Linha branca da saída das boxes mais curta (acaba na linha do Safety Car 2)."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-09-05",
          "titulo": "Race Director's Competition Notes (GP de Itália 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_italian_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 11
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 11,
          "onde": [],
          "sessoes": [
            "treino",
            "qualificacao_sprint",
            "qualificacao"
          ],
          "texto": "Nos treinos e qualificações, sair dos limites na T11 pode apagar essa volta e a seguinte."
        }
      ],
      "nome": "Monza (Itália)",
      "pista": "monza",
      "regresso_pista": [
        {
          "confirmado": true,
          "curvas": [
            1,
            2
          ],
          "texto": "Na escapatória da primeira chicane (T1–T2), contornar o fim de cada fila de blocos de esferovite e voltar no fim da escapatória."
        },
        {
          "confirmado": true,
          "curvas": [
            4,
            5
          ],
          "texto": "Quem falhar a T4 e passar à direita da gravilha fica à direita da linha e do pino amarelos e só volta no fim da escapatória, depois da T5."
        }
      ]
    },
    "f1/2026/red_bull_ring": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            3,
            10
          ],
          "texto": "Zebras altas retiradas no ápice da T3 e da T10."
        },
        {
          "confirmado": true,
          "curvas": [],
          "texto": "Linhas da velocidade das boxes antecipadas (cerca de 18 m na entrada e 23 m na saída)."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-06-25",
          "titulo": "Race Director's Competition Notes (GP da Áustria 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_austrian_grand_prix_-_race_directors_competition_notes.pdf"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 17
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 10,
          "onde": [],
          "texto": "Na T10, sair dos limites apaga essa volta e a seguinte."
        }
      ],
      "nome": "Red Bull Ring (Áustria)",
      "pista": "red_bull_ring"
    },
    "f1/2026/shanghai": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            3
          ],
          "texto": "Parte de trás da zebra do ápice da T3 mais baixa."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fim_de_semana": {
        "confirmado": true,
        "formato": "sprint"
      },
      "fontes": [
        {
          "data": "2026-03-13",
          "titulo": "Race Director's Competition Notes (GP da China 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_chinese_grand_prix_-_race_directors_competition_notes_v3.pdf",
          "versao": "V3"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 2
        }
      },
      "nome": "Xangai (China)",
      "pista": "shanghai"
    },
    "f1/2026/silverstone": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            3
          ],
          "texto": "Relva na saída da T3 trocada por asfalto."
        },
        {
          "confirmado": true,
          "curvas": [
            15
          ],
          "texto": "Faixa de asfalto nova atrás da zebra na entrada da T15, lado esquerdo."
        },
        {
          "confirmado": true,
          "curvas": [
            17,
            18
          ],
          "texto": "Tirada a zebra \"salsicha\" vermelha atrás da zebra do ápice da T17 e da T18."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fim_de_semana": {
        "confirmado": true,
        "formato": "sprint"
      },
      "fontes": [
        {
          "data": "2026-07-02",
          "titulo": "Race Director's Competition Notes (GP da Grã-Bretanha 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_british_grand_prix_-_race_directors_competition_notes.pdf"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 7
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 18,
          "onde": [],
          "texto": "Na T18, sair dos limites apaga essa volta e a seguinte."
        }
      ],
      "nome": "Silverstone (Grã-Bretanha)",
      "pista": "silverstone"
    },
    "f1/2026/spa_francorchamps": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            5
          ],
          "texto": "Ápice da T5: a relva com betão atrás da zebra passou a asfalto."
        },
        {
          "confirmado": true,
          "curvas": [
            19
          ],
          "texto": "Início da zebra do ápice da T19 mais suave."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-07-16",
          "titulo": "Race Director's Competition Notes (GP da Bélgica 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_belgian_grand_prix_-_race_directors_competition_notes.pdf"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 10
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 19,
          "onde": [
            "saida"
          ],
          "texto": "Na saída da T19, sair dos limites pode apagar essa volta e a seguinte."
        }
      ],
      "nome": "Spa-Francorchamps (Bélgica)",
      "pista": "spa_francorchamps"
    },
    "f1/2026/suzuka": {
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-03-27",
          "titulo": "Race Director's Competition Notes (GP do Japão 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_japanese_grand_prix_-_race_directors_competition_notes_v2.pdf",
          "versao": "V2"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 13
        }
      },
      "limites_pista": [
        {
          "confirmado": true,
          "consequencia": "apaga_volta_e_seguinte",
          "curva": 17,
          "onde": [
            "apice",
            "saida"
          ],
          "texto": "Na T17, sair dos limites no ápice (a entrada) ou na saída apaga essa volta e a seguinte."
        }
      ],
      "nome": "Suzuka (Japão)",
      "pista": "suzuka"
    },
    "f1/2026/yas_marina": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            9
          ],
          "texto": "Zebra da saída da T9 prolongada."
        },
        {
          "confirmado": true,
          "curvas": [
            6
          ],
          "texto": "Linha branca mais larga no ápice da T6."
        },
        {
          "confirmado": true,
          "curvas": [
            9,
            12,
            13
          ],
          "texto": "Pinos nos ápices das T9, T12 e T13 reduzidos a um por curva."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fontes": [
        {
          "data": "2026-12-05",
          "titulo": "Race Director's Competition Notes (GP de Abu Dhabi 2026)",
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
    },
    "f1/2026/zandvoort": {
      "alteracoes_circuito": [
        {
          "confirmado": true,
          "curvas": [
            8
          ],
          "texto": "Início da zebra do ápice da T8 mais suave."
        }
      ],
      "ano": 2026,
      "categoria": "f1",
      "fim_de_semana": {
        "confirmado": true,
        "formato": "sprint"
      },
      "fontes": [
        {
          "data": "2026-08-20",
          "titulo": "Race Director's Competition Notes (GP dos Países Baixos 2026)",
          "url": "https://www.fia.com/system/files/decision-document/2026_dutch_grand_prix_-_race_directors_competition_notes.pdf"
        }
      ],
      "jogos": {
        "f1-25": {
          "track_id": 26
        }
      },
      "nome": "Zandvoort (Países Baixos)",
      "pista": "zandvoort",
      "regresso_pista": [
        {
          "confirmado": true,
          "curvas": [
            1
          ],
          "texto": "Quem falhar a T1 e seguir em frente segue a estrada junto às barreiras de pneus e volta na saída da T1."
        },
        {
          "confirmado": true,
          "curvas": [
            8,
            9
          ],
          "texto": "Quem falhar a T8 e seguir em frente segue a estrada junto às barreiras de pneus e volta na T9."
        },
        {
          "confirmado": true,
          "curvas": [
            11,
            12
          ],
          "texto": "Quem falhar a T11 e seguir em frente segue a estrada junto às barreiras de pneus e volta na T12."
        }
      ]
    }
  }
};
