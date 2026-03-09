# Tables de Finales Syzygy

## Concept

Les tables de Syzygy contiennent le résultat théorique parfait de toutes les positions avec un petit nombre de pièces. Dès que le nombre de pièces sur l'échiquier tombe sous un seuil, le moteur connaît le résultat exact sans avoir à chercher jusqu'au mat.

## Types de tables

### WDL (Win/Draw/Loss)

Résultat en 5 catégories :

| Score | Valeur | Signification |
|-------|--------|---------------|
| WDLWin | +2 | Gain avec jeu parfait |
| WDLCursedWin | +1 | Gain théorique, mais nulle par règle des 50 coups |
| WDLDraw | 0 | Nulle |
| WDLBlessedLoss | -1 | Perte théorique, mais nulle par règle des 50 coups |
| WDLLoss | -2 | Perte avec jeu parfait |

Fichiers : `*.rtbw`, identifiés par les octets magiques `0xD7 0x66 0x0C 0xA5`.

### DTZ (Distance To Zeroing)

Nombre de demi-coups jusqu'au prochain événement "zéro" : capture, poussée de pion, ou mat. Utilisé pour choisir le coup optimal parmi les coups gagnants.

Fichiers : `*.rtbz`, identifiés par les octets magiques `0x71 0xE8 0x23 0x5D`.

## Stockage et compression

### Format

Les tables utilisent une compression multi-niveaux :
- **Huffman** : les résultats sont encodés en codes de longueur variable.
- **Blocs** : les données sont découpées en blocs de taille fixe.
- **Index clairsemé** : un index permet de sauter directement au bon bloc.
- **Arbre LR** : structure de noeud pour décoder les symboles Huffman.

### Accès

Les fichiers sont projetés en mémoire (**memory mapping**) via mmap (Unix) ou MapViewOfFile (Windows). Le système d'exploitation gère le chargement paresseux des pages nécessaires.

### Tailles typiques

| Pièces | Taille approximative |
|--------|---------------------|
| 5 | ~1 Go |
| 6 | ~150 Go |
| 7 | ~140 To (compressé) |

## Indexation interne

### Table de hachage principale

Les tables sont organisées dans une table de hachage de **4096 entrées** indexée par les 12 bits de poids faible de la clé matérielle. Le hachage Robin Hood assure une distribution uniforme.

### Lookup d'une position

1. Calculer la clé matérielle de la position.
2. Chercher la table correspondante dans la table de hachage.
3. Indexer la position dans la table (combinaison du placement des pièces).
4. Décoder le résultat via l'arbre Huffman.

## Utilisation dans la recherche

### Au noeud racine

Si la position racine est dans les tables :
```
Pour chaque coup légal :
    Jouer le coup
    Consulter la table WDL pour la position résultante
    Consulter la table DTZ pour le classement
    Annuler le coup
Trier les coups par : WDL décroissant, puis DTZ croissant (gain le plus rapide)
```

### En cours de recherche

```
Condition : nombre_de_pièces <= SyzygyProbeLimit
            ET profondeur >= SyzygyProbeDepth
            ET droits_de_roque == 0     (les tables n'incluent pas les roques)

Consulter probe_wdl(position)
Convertir le résultat en score interne :
    Gain  → VALUE_TB - ply  (score élevé, ajusté par la distance)
    Nulle → VALUE_DRAW
    Perte → -VALUE_TB + ply

Stocker dans la TT avec profondeur maximale et BOUND_EXACT
```

## Conversion des scores

```
VALUE_TB = VALUE_MATE_IN_MAX_PLY - 1 = 31753
```

Un gain TB est scoré comme un "quasi-mat" : très élevé mais distinguable d'un vrai mat.

## Configuration

| Option | Défaut | Plage | Description |
|--------|--------|-------|-------------|
| SyzygyPath | "" | chemin(s) | Répertoire(s) séparés par `:` ou `;` |
| SyzygyProbeDepth | 1 | 1-100 | Profondeur minimale pour consulter |
| Syzygy50MoveRule | true | bool | Traiter les gains maudits comme des nulles |
| SyzygyProbeLimit | 7 | 0-7 | Max pièces (0 = désactivé) |

## Thread-safety

Les tables sont en **lecture seule** après initialisation. Tous les threads peuvent les consulter simultanément sans synchronisation.
