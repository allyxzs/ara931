<p align="center">
  <img src="assets/logo.svg" width="96" alt="Logo do ARA 931 · Planejamento de Longo Prazo: montanha nevada com trilha em zigue-zague, barraca de acampamento-base e bandeirinha vermelha no cume">
</p>

# ARA 931 · Planejamento de Longo Prazo

> **A meta é o cume; os marcos são as bandeirinhas da trilha — e a trilha se adapta ao caminho.**

![Demonstração do ARA 931 · Planejamento de Longo Prazo: um alpinista sobe a trilha em zigue-zague plantando as bandeirinhas dos marcos até o cume](assets/demo.gif)

`Rust (só stdlib)` · `100% local e privado` · `127.0.0.1:9310` · `sem crates externas` · `MIT`

Planos de meses e anos que se adaptam ao caminho: você decompõe uma
**meta de longo prazo** em **marcos** com duração em meses e
**dependências** ("a reforma só começa depois de alugar o ponto") num
arquivo JSON, e o ARA 931 agenda a expedição inteira pelo **método do
caminho crítico (CPM)** — início e fim mais cedo e mais tarde de cada
marco, a **folga** de cada um, o **caminho crítico** que não pode
atrasar, o que acontece quando um marco **atrasa** (a propagação pelas
dependências, o que a folga absorve e quanto o cume anda) e os
**cenários** otimista, base e pessimista. A interface é um **mapa de
trilha de montanha** em pergaminho: curvas de nível, cume nevado,
trilha em zigue-zague, barracas nos acampamentos-base e uma
bandeirinha por marco — vermelha no caminho crítico, verde-azulada
fora dele. Nenhum dado sai do computador: não há conta, nuvem,
telemetria nem fonte externa — e nada de fingir IA: é algoritmo
clássico de cronograma, determinístico, sobre as suas premissas.

> **Ressalva honesta:** as datas são uma **simulação de brinquedo
> sobre as durações que você informou**. Elas servem para enxergar
> dependências, folgas e o efeito de um atraso — não são promessa de
> que a vida obedeça ao cronograma, nem substituem o seu julgamento
> sobre prazos, custos e riscos reais.

![Print do mapa de trilha do ARA 931 com os 10 marcos da Expedição Padaria da Serra, o caminho crítico em vermelho e o caderno de campo com cenários e atrasos](assets/print.png)

![Mapa de trilha em SVG gerado pelo próprio código: 10 marcos, 26 meses até o cume em mar/2029 e o caminho crítico em vermelho](assets/grafico.svg)

## O que ele calcula

| Pergunta | Como responde |
|---|---|
| Quando cada marco começa e termina? | passagem para frente do CPM: um marco começa quando **todas** as dependências terminam; o fim é início + duração |
| Quanto cada marco pode escorregar? | **folga total**: passagem para trás a partir da chegada — início mais tarde menos início mais cedo |
| O que não pode atrasar de jeito nenhum? | **caminho crítico**: marcos com folga zero encadeados da partida ao cume; qualquer atraso neles empurra a chegada mês a mês |
| E se um marco atrasar? | **replanejamento**: soma o atraso à duração, reagenda tudo e mostra marco a marco quem se move, o que a folga absorve e o impacto final na chegada (meses negativos adiantam) |
| E se tudo der certo / errado? | **cenários** otimista/base/pessimista com as durações `otimista_meses`/`pessimista_meses` de cada marco (sem elas, −25% / +25%) |
| O plano faz sentido? | validação: ids únicos, durações ≥ 1 mês, dependências existentes e **sem ciclo** — o erro nomeia o ciclo encontrado |

Tudo é determinístico e em meses inteiros, com data de partida fixa do
plano (`inicio`, formato `AAAA-MM`): a demo, o mapa e o `grafico.svg`
saem idênticos em qualquer máquina, sem depender do relógio.

## Demonstração (valores reais)

`./bin/ara931 demo` usa a **Expedição Padaria da Serra** de
[`exemplo/plano.json`](exemplo/plano.json) — abrir uma padaria
artesanal em 10 marcos a partir de jan/2027, embutida no binário:

```text
ARA 931 · Planejamento de Longo Prazo — mapa de trilha de demonstração
Expedição Padaria da Serra — Abrir uma padaria artesanal própria, com forno a lenha e cardápio testado
Partida: jan/2027 · 10 marcos · chegada ao cume: mar/2029 (26 meses (2 anos e 2 meses))

Marcos (início → fim mais cedo, folga):
  ★ crítico curso          jan/2027 → out/2027 · 9 meses · folga 0 meses · depende de: —
            poupanca       jan/2027 → jan/2028 · 12 meses (1 ano) · folga 1 mês · depende de: —
  ★ crítico plano          out/2027 → fev/2028 · 4 meses · folga 0 meses · depende de: curso
  ★ crítico local          fev/2028 → mai/2028 · 3 meses · folga 0 meses · depende de: poupanca, plano
            equipamentos   mai/2028 → set/2028 · 4 meses · folga 2 meses · depende de: local
            licencas       mai/2028 → out/2028 · 5 meses · folga 4 meses · depende de: local
  ★ crítico reforma        mai/2028 → nov/2028 · 6 meses · folga 0 meses · depende de: local
            cardapio       set/2028 → nov/2028 · 2 meses · folga 3 meses · depende de: curso, equipamentos
  ★ crítico equipe         nov/2028 → fev/2029 · 3 meses · folga 0 meses · depende de: reforma, equipamentos
  ★ crítico abertura       fev/2029 → mar/2029 · 1 mês · folga 0 meses · depende de: equipe, licencas, cardapio

Caminho crítico (sem folga — qualquer atraso aqui empurra o cume):
  curso → plano → local → reforma → equipe → abertura

Cenários (mesmas dependências, durações diferentes):
  otimista    chegada out/2028 · 21 meses (1 ano e 9 meses) · caminho crítico: curso → plano → local → reforma → equipe → abertura
  base        chegada mar/2029 · 26 meses (2 anos e 2 meses) · caminho crítico: curso → plano → local → reforma → equipe → abertura
  pessimista  chegada fev/2030 · 37 meses (3 anos e 1 mês) · caminho crítico: curso → plano → local → reforma → equipe → abertura

E se atrasar? (replanejamento com propagação)
Replanejamento: 'equipamentos' atrasa 2 mês(es) (4 meses → 6 meses)
  Fins que se movem:
    equipamentos   set/2028 → nov/2028 (+2 mês(es))
    cardapio       nov/2028 → jan/2029 (+2 mês(es))
  Chegada ao cume: mar/2029 — o atraso foi absorvido pela folga.
Replanejamento: 'poupanca' atrasa 3 mês(es) (12 meses (1 ano) → 15 meses (1 ano e 3 meses))
  Fins que se movem:
    poupanca       jan/2028 → abr/2028 (+3 mês(es))
    local          mai/2028 → jul/2028 (+2 mês(es))
    reforma        nov/2028 → jan/2029 (+2 mês(es))
    equipamentos   set/2028 → nov/2028 (+2 mês(es))
    licencas       out/2028 → dez/2028 (+2 mês(es))
    cardapio       nov/2028 → jan/2029 (+2 mês(es))
    equipe         fev/2029 → abr/2029 (+2 mês(es))
    abertura       mar/2029 → mai/2029 (+2 mês(es))
  Chegada ao cume: mar/2029 → mai/2029 (+2 mês(es) no total: 28 meses (2 anos e 4 meses))
Replanejamento: 'reforma' atrasa 2 mês(es) (6 meses → 8 meses)
  Fins que se movem:
    reforma        nov/2028 → jan/2029 (+2 mês(es))
    equipe         fev/2029 → abr/2029 (+2 mês(es))
    abertura       mar/2029 → mai/2029 (+2 mês(es))
  Chegada ao cume: mar/2029 → mai/2029 (+2 mês(es) no total: 28 meses (2 anos e 4 meses))

Modelo de brinquedo: as datas saem das durações informadas no plano;
servem para enxergar dependências e folgas, não são promessa.
```

Repare nas três lições da trilha: **equipamentos** pode atrasar 2 meses
sem custo (a folga absorve); **poupança** só tem 1 mês de folga, então
atrasar 3 empurra 8 marcos e o cume anda 2; e **reforma**, no caminho
crítico, propaga o atraso inteiro. É exatamente para enxergar isso
antes que aconteça que o mapa existe.

## Como rodar

Pré-requisito: Rust (`cargo`) — nenhuma crate externa é baixada.

```sh
./bin/ara931 demo                          # demonstração determinística
./bin/ara931 planejar exemplo/plano.json   # agenda o seu plano
./bin/ara931 replanejar equipamentos 2     # e se atrasar 2 meses?
./bin/ara931 replanejar poupanca 3         # propagação completa
./bin/ara931 cenarios                      # otimista / base / pessimista
./bin/ara931 marcos                        # marcos, datas e folgas
./bin/ara931 grafico                       # regera assets/grafico.svg
./bin/ara931 serve                         # mapa em http://127.0.0.1:9310/
./bin/ara931 --help                        # ajuda completa
```

Ou via `make`: `make build`, `make test`, `make demo`, `make grafico`,
`make serve`, `make assets`, `make check`, `make clean`.

Na página do mapa, clique numa bandeirinha para ver o marco, arraste o
controle de atraso no **caderno de campo** e replante a trilha, ou
troque entre os cenários otimista/base/pessimista — as bandeirinhas se
reorganizam na montanha conforme o novo cronograma.

## O seu plano

Copie [`exemplo/plano.json`](exemplo/plano.json) e troque pelos seus
marcos. Cada marco tem `id`, `nome`, `curto` (rótulo da bandeirinha),
`duracao_meses`, `otimista_meses`/`pessimista_meses` (opcionais),
`depende_de` (ids que precisam terminar antes) e `acampamento`
(opcional — ganha uma barraca no mapa; use `"Cume"` no marco final).
Depois: `./bin/ara931 planejar meu-plano.json`.

## API local (JSON)

Servidor só em `127.0.0.1:9310`, sem rede externa:

| Rota | O que devolve |
|---|---|
| `GET /api/health` | `{"ok":true,"agente":"ara931","nome":"Planejamento de Longo Prazo","porta":9310}` |
| `GET /api/demo` | resumo: total, chegada, caminho crítico, cenários e dois atrasos de exemplo |
| `GET /api/plano` | plano de exemplo agendado, com posição de cada bandeirinha no mapa |
| `POST /api/planejar` | agenda: `{}` (exemplo), `{"cenario":"pessimista"}` ou um plano completo no corpo |
| `POST /api/replanejar` | `{"marco":"poupanca","atraso_meses":3}` → impacto, marcos deslocados e o plano novo |

Erros em JSON com status 400 (pedido/plano inválido), 404 (marco ou
rota inexistente) e 405 (método errado).

## Testes

```sh
cargo test        # ou: make test
make check        # testes + grafico.svg conferido byte a byte + comandos no exemplo
```

18 testes de integração em `tests/integracao.rs`: âncoras do
cronograma de exemplo (26 meses, caminho crítico, folgas), dependências
mandando no início, atraso absorvido pela folga × propagado, adiantar
marco crítico, cenários, ciclo de dependências e validações, o
analisador JSON próprio, demo/gráfico determinísticos e a API
(health/demo/planejar/replanejar/erros) e a página offline.

## Privacidade

100% local e privado: o servidor escuta apenas em `127.0.0.1`, a página
não carrega CDN, fonte ou qualquer recurso externo, não há contas,
telemetria nem chamadas de rede. Os seus planos ficam nos seus
arquivos JSON, na sua máquina. Só a biblioteca padrão do Rust — zero
crates externas.

## Licença

MIT — veja [LICENSE](LICENSE). Copyright (c) 2026 allyxzs.

---

Família ARA 9xx · Inteligência & Pesquisa — agente 931, Planejamento de
Longo Prazo.
