# Protocole UCI

## Principe

UCI (Universal Chess Interface) est le protocole texte entre le moteur et l'interface graphique. Le moteur lit des commandes sur stdin et écrit ses réponses sur stdout.

## Commandes → Moteur

### Identification

| Commande | Réponse |
|----------|---------|
| `uci` | `id name Stockfish ...`, `id author ...`, liste des options, `uciok` |
| `isready` | `readyok` (après que toute opération en cours soit terminée) |

### Configuration

| Commande | Effet |
|----------|-------|
| `setoption name <N> value <V>` | Modifier l'option N (comparaison insensible à la casse) |
| `ucinewgame` | Vider la TT, réinitialiser les historiques |

### Position

```
position startpos [moves e2e4 e7e5 ...]
position fen <fen_string> [moves ...]
```

### Recherche

```
go [wtime <ms>] [btime <ms>] [winc <ms>] [binc <ms>]
   [movestogo <n>] [depth <n>] [nodes <n>] [movetime <ms>]
   [infinite] [ponder] [mate <n>]
   [searchmoves <coup1> <coup2> ...]
```

| Paramètre | Description |
|-----------|-------------|
| `wtime` / `btime` | Temps restant blanc/noir (ms) |
| `winc` / `binc` | Incrément par coup (ms) |
| `movestogo` | Coups avant le prochain contrôle |
| `depth` | Profondeur maximale |
| `nodes` | Noeuds maximum |
| `movetime` | Temps exact par coup (ms) |
| `infinite` | Réfléchir indéfiniment |
| `ponder` | Réfléchir pendant le tour adverse |
| `mate` | Chercher un mat en N coups |
| `searchmoves` | Restreindre la recherche à ces coups |

### Contrôle

| Commande | Effet |
|----------|-------|
| `stop` | Interrompre la recherche, retourner le meilleur coup |
| `ponderhit` | L'adversaire a joué le coup anticipé |
| `quit` | Arrêter le moteur |

## Moteur → Interface

### Pendant la recherche (lignes `info`)

```
info depth <d> seldepth <sd> multipv <m>
     score cp <centipions> [lowerbound | upperbound]
     [score mate <n>]
     [wdl <w> <d> <l>]
     nodes <n> nps <nps> hashfull <h> tbhits <t> time <ms>
     pv <coup1> <coup2> ...
```

| Champ | Description |
|-------|-------------|
| `depth` | Profondeur de la dernière itération complète |
| `seldepth` | Profondeur sélective maximale atteinte |
| `multipv` | Numéro de la variation (1, 2, ... si MultiPV > 1) |
| `score cp` | Score en centipions |
| `score mate` | Mat en N coups (positif = nous matons, négatif = nous sommes matés) |
| `wdl` | Probabilités Gain/Nulle/Perte en pour mille (si UCI_ShowWDL) |
| `nodes` | Nombre total de noeuds explorés |
| `nps` | Noeuds par seconde |
| `hashfull` | Taux de remplissage de la TT (pour mille) |
| `tbhits` | Consultations de tables de finales |
| `time` | Temps écoulé (ms) |
| `pv` | Variation principale (séquence de coups) |

### Coup en cours

```
info depth <d> currmove <coup> currmovenumber <n>
```

### Fin de recherche

```
bestmove <coup> [ponder <coup2>]
```

## Notation des coups

Format : case_source + case_destination [+ lettre_promotion]

```
e2e4      pion e2 vers e4
g1f3      cavalier g1 vers f3
e7e8q     promotion dame
e1g1      petit roque (e1h1 en Chess960)
```

Les lettres de promotion : `q` (dame), `r` (tour), `b` (fou), `n` (cavalier).

## Conversion du score

### Centipions

Le score interne est converti via un modèle WDL calibré sur le matériel :
```
a = coefficients(matériel)    // fonction polynomiale du matériel restant
centipions = 100 × score_interne / a
```

La conversion n'est pas linéaire : 100 centipions correspond à "l'avantage d'un pion" dans des conditions moyennes, mais la relation exacte dépend du matériel.

### Mat

```
Si score > VALUE_MATE_IN_MAX_PLY :
    mate_en_coups = (VALUE_MATE - score + 1) / 2     (positif)
Si score < VALUE_MATED_IN_MAX_PLY :
    mate_en_coups = -(VALUE_MATE + score) / 2         (négatif)
```

### WDL (Win/Draw/Loss)

Les probabilités sont calculées à partir du score et du matériel restant, via un modèle sigmoïde calibré. Résultat en pour mille :
```
w + d + l = 1000
```

## Options UCI complètes

### Performance

| Option | Type | Défaut | Min | Max |
|--------|------|--------|-----|-----|
| Threads | spin | 1 | 1 | max(1024, 4 × CPU_cores) |
| Hash | spin | 16 | 1 | 33554432 (64-bit) / 2048 (32-bit) |
| Clear Hash | button | - | - | - |
| NumaPolicy | string | "auto" | - | - |

### Comportement

| Option | Type | Défaut | Min | Max |
|--------|------|--------|-----|-----|
| Ponder | check | false | - | - |
| MultiPV | spin | 1 | 1 | 256 |
| Skill Level | spin | 20 | 0 | 20 |
| Move Overhead | spin | 10 | 0 | 5000 |
| nodestime | spin | 0 | 0 | 10000 |

### Variantes et limitation

| Option | Type | Défaut |
|--------|------|--------|
| UCI_Chess960 | check | false |
| UCI_LimitStrength | check | false |
| UCI_Elo | spin | LowestElo (min) à HighestElo (max) |
| UCI_ShowWDL | check | false |

### Tablebases

| Option | Type | Défaut | Min | Max |
|--------|------|--------|-----|-----|
| SyzygyPath | string | "" | - | - |
| SyzygyProbeDepth | spin | 1 | 1 | 100 |
| Syzygy50MoveRule | check | true | - | - |
| SyzygyProbeLimit | spin | 7 | 0 | 7 |

### Réseaux

| Option | Type | Défaut |
|--------|------|--------|
| EvalFile | string | nn-9a0cc2a62c52.nnue |
| EvalFileSmall | string | nn-47fc8b7fff06.nnue |

### Skill Level (détail)

Quand Skill Level < 20, le moteur joue intentionnellement plus faiblement :
```
faiblesse = 120 - 2 × niveau
Pour chaque coup racine :
    perturbation = entier(faiblesse × (score_meilleur - score_coup)
                        + delta × (random % entier(faiblesse))) / 128
    score_coup -= perturbation
```

Les coups sont reclassés après perturbation. À niveau 0, la perturbation est maximale (faiblesse = 120).

## Commandes de débogage

| Commande | Description |
|----------|-------------|
| `d` | Afficher le plateau en ASCII |
| `eval` | Afficher le détail de l'évaluation |
| `flip` | Inverser le plateau |
| `bench [profondeur]` | Benchmark sur des positions prédéfinies |
| `compiler` | Informations du compilateur |
| `export_net [fichier1] [fichier2]` | Exporter les réseaux en fichiers |

## Position de départ

```
FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
```
