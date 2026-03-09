# Table de Transposition

## Rôle

La table de transposition (TT) stocke les résultats des positions déjà analysées pour éviter de les recalculer. Elle sert aussi de canal de communication entre les threads en Lazy SMP.

## Structure d'une entrée (10 octets)

Chaque entrée contient 6 champs compressés sur 80 bits :

| Champ | Taille | Description |
|-------|--------|-------------|
| `key16` | 16 bits | Bits de poids faible de la clé Zobrist |
| `depth8` | 8 bits | Profondeur - DEPTH_ENTRY_OFFSET (pour gérer les profondeurs négatives de quiescence) |
| `genBound8` | 8 bits | Génération (5 bits haut) + noeud PV (1 bit) + type de borne (2 bits bas) |
| `move16` | 16 bits | Meilleur coup encodé |
| `value16` | 16 bits (signé) | Score de la recherche |
| `eval16` | 16 bits (signé) | Évaluation statique |

### Décodage de genBound8

```
borne = genBound8 AND 3                   // bits 0-1 : NONE=0, UPPER=1, LOWER=2, EXACT=3
estPV = (genBound8 >> 2) AND 1            // bit 2
génération = genBound8 AND 0xF8           // bits 3-7 (masqué avec 11111000)
```

## Organisation en clusters

Les entrées sont groupées en **clusters de 3** avec 2 octets de padding = **32 octets** par cluster, aligné sur une ligne de cache.

```
Cluster (32 octets) :
  entrée[0] : 10 octets
  entrée[1] : 10 octets
  entrée[2] : 10 octets
  padding   : 2 octets
```

## Indexation

Pour trouver le cluster d'une clé Zobrist :
```
index_cluster = mul_hi64(clé, nombre_de_clusters)
```

`mul_hi64` calcule les 64 bits de poids fort du produit 128 bits `clé × nombre_de_clusters`. Cela distribue uniformément les clés sur toute la table.

## Consultation (probe)

1. Calculer l'index du cluster.
2. Examiner les 3 entrées du cluster.
3. Si `key16` d'une entrée correspond aux 16 bits bas de la clé cherchée → **hit**.
4. Sinon → **miss**. Identifier l'entrée la plus faible pour un éventuel remplacement.

Retourne un triplet : (hit?, données, handle_écriture).

## Cutoff TT

En noeud non-PV, le score TT peut provoquer un cutoff direct sans chercher :

```
Condition : pas PvNode ET pas de coup exclu
            ET profondeur_TT > profondeur - (valeur_TT <= beta)
            ET valeur_TT valide
            ET (valeur_TT >= beta ? borne contient LOWER : borne contient UPPER)
```

## Stratégie de remplacement

Quand on écrit une nouvelle entrée et que le cluster est plein, on remplace l'entrée la plus faible.

### Conditions de remplacement

On remplace si **au moins une** de ces conditions est vraie :
1. La borne est EXACT (l'entrée exacte a une valeur maximale).
2. La clé16 ne correspond pas (position différente, pas de perte d'information).
3. `new_depth - DEPTH_ENTRY_OFFSET + 2 × new_pv > old_depth8 - 4` (la nouvelle recherche est plus profonde, avec bonus pour les noeuds PV).
4. `relative_age(old_generation) ≠ 0` (l'entrée est périmée).

### Valeur de remplacement (pour choisir la plus faible)

```
valeur = depth8 - relative_age(generation8)
```

On remplace l'entrée avec la plus petite valeur (la moins profonde et/ou la plus ancienne).

### Âge relatif

```
relative_age = (GENERATION_CYCLE + current_generation - entry_genBound8) AND GENERATION_MASK
```

Avec :
- GENERATION_DELTA = 8 (incrément par recherche)
- GENERATION_CYCLE = 263 (255 + 8)
- GENERATION_MASK = 248 (0xF8, bits 3-7)

## Concurrence (thread-safety)

La TT est partagée entre tous les threads **sans verrou**. Les écritures concurrentes sont tolérées (data races intentionnelles). Quelques lectures peuvent obtenir des données incohérentes, mais :
- La clé16 de 16 bits détecte la plupart des corruptions.
- Le gain de performance (pas de verrou) compense largement les rares erreurs.
- La séparation lecture (TTData copie) / écriture (TTWriter) limite l'impact.

## Hashfull

Mesure du taux de remplissage (en pour mille) :
```
Échantillonner les 1000 premiers clusters
Compter les entrées dont relative_age <= maxAge × 8
Retourner : compte / 3   (car 3 entrées par cluster, résultat en pour mille)
```

## Dimensionnement

| Paramètre | Valeur |
|-----------|--------|
| Taille par défaut | 16 Mo |
| Minimum | 1 Mo |
| Maximum (64 bits) | 33 554 432 Mo (~33 To) |
| Maximum (32 bits) | 2 048 Mo |
| Option UCI | `Hash` |

L'allocation utilise des **large pages** (mmap ou VirtualAlloc avec huge pages) quand disponible, réduisant les défauts de TLB.
