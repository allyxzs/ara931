# Changelog — ARA 931 · Planejamento de Longo Prazo

## 1.0.0 — 2026-12-16

- Primeira versão: planejamento de longo prazo local em Rust (só
  stdlib, sem crates externas), família 9xx Inteligência & Pesquisa.
- Meta decomposta em marcos com duração em meses e dependências, em
  arquivo JSON (`exemplo/plano.json`: Expedição Padaria da Serra, 10
  marcos, partida fixa em jan/2027); validação de ids únicos, durações,
  dependências existentes e ciclo nomeado no erro.
- Núcleo CPM determinístico: início/fim mais cedo e mais tarde, folga
  total, caminho crítico encadeado, cenários otimista/base/pessimista
  (21/26/37 meses no exemplo) e replanejamento com propagação de
  atraso — absorvido pela folga ou empurrando o cume, marco a marco.
  Datas rotuladas como modelo/simulação de brinquedo sobre as
  durações informadas.
- CLI: `demo` determinística, `planejar`, `replanejar`, `cenarios`,
  `marcos`, `grafico`, `serve`, `--version`/`--help`; `--arquivo` para
  usar o próprio plano em qualquer comando.
- Mapa de trilha de montanha interativo em `127.0.0.1:9310`:
  pergaminho com curvas de nível, cume nevado, trilha em zigue-zague,
  barracas nos acampamentos-base e bandeirinha por marco (vermelha no
  caminho crítico); clique num marco, atrase com o controle do
  caderno de campo e troque de cenário.
- API JSON local: `/api/health`, `/api/demo`, `/api/plano`,
  `POST /api/planejar` (cenário ou plano próprio) e
  `POST /api/replanejar` (200/400/404/405).
- `assets/grafico.svg` gerado pelo próprio código e conferido byte a
  byte no CI; `demo.gif`/`print.png` (820×460) gerados com PIL a partir
  dos dados reais (`tools/make_assets.py`), com o alpinista subindo a
  trilha e plantando as bandeirinhas.
- 18 testes de integração (núcleo CPM, propagação, cenários, ciclo,
  demo, API, gráfico, página offline).
