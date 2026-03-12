# Chess Engine

Moteur d'échecs UCI écrit en Rust, inspiré de Stockfish (évaluation classique, pas de NNUE).

## Compilation

```bash
cargo build --release
```

## Utilisation

```bash
# Mode UCI (compatible avec Arena, CuteChess, etc.)
./target/release/chess_engine

# Benchmark intégré
./target/release/chess_engine bench
```

## Fonctionnalités

- Recherche alpha-beta avec PVS, iterative deepening, aspiration windows
- Null move pruning, LMR, singular extension, ProbCut
- Table de transposition partagée (Lazy SMP)
- Évaluation classique : PSQT, structure de pions, mobilité, sécurité du roi, pions passés, menaces, espace
- Ordonnancement des coups : history heuristic, killer moves, countermove, continuation history
- Gestion du temps adaptative
- Livre d'ouvertures intégré

## Tests

```bash
cargo test
```

## Estimation Elo - 2650

```bash
# Nécessite python-chess et Stockfish
python3 tools/test_elo.py --games 20 --time 2.0
```
