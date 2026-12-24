import {
  CloudRain, Disc3, Eye, Fuel, Gavel, type LucideIcon, Route, SlidersHorizontal, Timer, Wrench,
} from "lucide-react";
import type { IdEspecialista } from "@/lib/equipa-sessao";

/** O ícone de cada especialista: o mesmo no cartão da equipa e na conversa com o engenheiro. */
export const ICONE_ESPECIALISTA: Record<IdEspecialista, LucideIcon> = {
  performance: Timer, spotter: Eye, diretor: Gavel, pneus: Disc3, energia: Fuel, estratega: Route,
  meteorologia: CloudRain, setup: SlidersHorizontal, sistemas: Wrench,
};
