import {
  Award, Bot, ChartColumn, ScrollText, Download, FlaskConical, Building2, CalendarDays, CreditCard, MessageSquare, Star, Dumbbell, Euro, FileText, Globe, Languages, IdCard, Link, type LucideIcon, Mic, Monitor, ShieldCheck,
  Film, Fingerprint, Gift, Headset, Swords, Timer,
  TrendingUp, Trophy, UserCog, User, UserPlus, UserX, Users, Eye, Gauge, Settings, ShieldAlert,
} from "lucide-react";
import type { IdModulo, IdPagina } from "@/lib/modulos";

// Ícones de linha (lucide, servidos pelo próprio site): um só pacote, um só traço.
export const TRACO = 1.75;

export const ICONE_MODULO: Record<IdModulo, LucideIcon> = {
  sessoes: Timer,
  licenca: IdCard,
  equipa: Users,
  plano: CreditCard,
  pcs: Monitor,
  admin: ShieldCheck,
};

export const ICONE_PAGINA: Record<IdPagina, LucideIcon> = {
  sessoes: Timer,
  clips: Film,
  progresso: TrendingUp,
  desafios: Trophy,
  desafioSemanal: CalendarDays,
  campeonatos: Award,
  treino: Dumbbell,
  estilo: Fingerprint,
  licenca: IdCard,
  convites: UserPlus,
  avaliacao: MessageSquare,
  paginaPublica: Eye,
  minhaEquipa: Settings,
  plano: CreditCard,
  equipa: Users,
  duelo: Swords,
  pcs: Monitor,
  ligar: Link,
  linguas: Languages,
  voz: Mic,
  ia: Bot,
  conversaAdmin: Headset,
  empresa: Building2,
  relatorios: FileText,
  custos: Euro,
  linguasPedidas: Languages,
  avaliacoes: Star,
  desafiosSemanais: CalendarDays,
  campeonatosAdmin: Award,
  voltasSuspeitas: ShieldAlert,
  paises: Globe,
  utilizadores: UserCog,
  pagamentos: CreditCard,
  precosAdmin: Euro,
  beta: FlaskConical,
  perfil: User,
  exportar: Download,
  apagarConta: UserX,
  betaAdmin: FlaskConical,
  recompensasAdmin: Gift,
  auditoria: ScrollText,
  metricas: ChartColumn,
  extrasAdmin: Gauge,
};

/** Classes de cor de cada módulo (texto e fundo suave). Escritas por extenso para o
 *  Tailwind as encontrar. */
export const COR_MODULO: Record<string, { texto: string; fundo: string }> = {
  cobre: { texto: "text-cobre", fundo: "bg-cobre/12" },
  roxo: { texto: "text-roxo", fundo: "bg-roxo/12" },
  "vermelho-dado": { texto: "text-vermelho-dado", fundo: "bg-vermelho-dado/12" },
  verde: { texto: "text-verde", fundo: "bg-verde/12" },
  "texto-2": { texto: "text-texto-2", fundo: "bg-superficie-2" },
};
