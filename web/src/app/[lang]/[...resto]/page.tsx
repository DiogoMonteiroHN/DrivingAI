import { notFound } from "next/navigation";

// Qualquer caminho desconhecido dentro de uma língua dá a página de "não encontrado"
// dessa língua (com o layout, a CSP com nonce e o tema do utilizador).
export default function Resto() {
  notFound();
}
