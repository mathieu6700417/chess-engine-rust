# Heuristiques d'Historique

## Formule de mise à jour universelle

Toutes les tables d'historique utilisent la même formule à saturation douce :

```
bonus_clampé = clamp(bonus, -D, D)
nouvelle_valeur = ancienne_valeur + bonus_clampé - ancienne_valeur × |bonus_clampé| / D
```

Propriétés :
- La valeur reste toujours dans [-D, D].
- Les mises à jour récentes dominent les anciennes (les vieilles valeurs s'estompent).
- Proche de 0, les mises à jour sont linéaires ; proche des limites, elles ralentissent.

## Tables d'historique

### Vue d'ensemble

| Table | Dimensions | Limite D | Indexation | Partagée? |
|-------|-----------|----------|------------|-----------|
| ButterflyHistory | [2][65536] | 7183 | [couleur][coup_raw] | Non |
| LowPlyHistory | [5][65536] | 7183 | [ply 0-4][coup_raw] | Non |
| CapturePieceToHistory | [16][64][8] | 10692 | [pièce][destination][type_capturée] | Non |
| PieceToHistory | [16][64] | 30000 | [pièce][destination] | Non |
| ContinuationHistory | [2][2] × [16][64] × [16][64] | 30000 | [enÉchec][capture] × [pièce_prev][dest_prev] × [pièce][dest] | Non |
| PawnHistory | [8192×threads][16][64] | 8192 | [clé_pions % taille][pièce][destination] | Oui (atomique) |
| TTMoveHistory | scalaire | 8192 | N/A | Non |

### Valeurs initiales

| Table | Valeur initiale |
|-------|----------------|
| mainHistory (ButterflyHistory) | 0 |
| captureHistory | -689 |
| continuationHistory | -541 |
| lowPlyHistory | 100 |
| pawnHistory | -1238 |
| continuationCorrectionHistory | 7 |
| correctionHistory | 0 |

### Vieillissement de mainHistory

À chaque nouvelle recherche, les valeurs de mainHistory sont réduites :
```
pour chaque entrée : valeur = valeur × 778 / 1024
```

Cela donne un facteur de décroissance d'environ 0.76 par recherche.

## Historiques de correction

### Types

| Type | Indexation | Rôle |
|------|-----------|------|
| Pawn | clé_pions % taille | Corriger l'évaluation selon la structure de pions |
| Minor | clé_pièces_mineures % taille | Corriger selon les cavaliers/fous |
| NonPawnWhite | clé_nonpion_blanc % taille | Corriger selon le matériel blanc |
| NonPawnBlack | clé_nonpion_noir % taille | Corriger selon le matériel noir |
| Continuation (ply-2) | [pièce_prev][dest_prev] × [pièce][dest] | Corriger selon le contexte tactique (2 demi-coups) |
| Continuation (ply-4) | idem | Corriger selon le contexte (4 demi-coups) |

Toutes les corrections ont une limite D = **1024** et une taille dynamique de base **65536 × nombre_de_threads**.

### Calcul de la valeur de correction

Lors de l'évaluation statique, les corrections sont combinées :
```
pcv  = correction_pion[couleur]
micv = correction_mineure[couleur]
wnpcv = correction_nonpion_blanc[couleur]
bnpcv = correction_nonpion_noir[couleur]
cntcv = correction_continuation_ply2 + correction_continuation_ply4
        (ou 8 si pas de coup précédent valide)

correction_value = 11433 × pcv + 8823 × micv + 12749 × (wnpcv + bnpcv) + 8022 × cntcv
```

### Application à l'évaluation statique

```
eval_corrigée = clamp(eval_brute + correction_value / 131072,
                      VALUE_TB_LOSS_IN_MAX_PLY + 1,
                      VALUE_TB_WIN_IN_MAX_PLY - 1)
```

### Mise à jour des corrections

Quand le score de recherche diffère de l'évaluation statique :
```
bonus = clamp(score - eval_statique, -CORRECTION_HISTORY_LIMIT, CORRECTION_HISTORY_LIMIT)

correction_pion[couleur]              << bonus
correction_mineure[couleur]           << bonus × 155 / 128
correction_nonpion_blanc[couleur]     << bonus × 181 / 128
correction_nonpion_noir[couleur]      << bonus × 181 / 128
correction_continuation_ply2[pièce][dest] << bonus × 129 / 128
correction_continuation_ply4[pièce][dest] << bonus × 61 / 128
```

## Mise à jour lors d'un cutoff (update_all_stats)

Quand le meilleur coup est trouvé :

### Calcul des bonus/malus

```
bonus = min(124 × profondeur - 84, 1376) + 349 × (meilleur_coup == coup_TT) + statScore_parent / 32
malus = min(872 × profondeur - 212, 2104)
```

### Pour le meilleur coup (bonus)

```
// Coups calmes
update_quiet_histories(meilleur_coup, bonus × 810 / 1024)

// Captures
captureHistory[pièce][dest][type_capturée] << bonus × 1290 / 1024
```

### Pour les coups qui ont échoué (malus)

```
actualMalus = malus × 1159 / 1024

Pour chaque coup calme essayé avant le meilleur :
    update_quiet_histories(coup, -actualMalus)
    actualMalus = actualMalus × 963 / 1024    // dégradation progressive

Pour chaque capture essayée avant la meilleure :
    captureHistory[pièce][dest][type_capturée] << -malus × 1561 / 1024
```

### Pénalité du coup précédent de l'adversaire

```
contHist du coup_précédent << -malus × 596 / 1024
```

### update_quiet_histories (détail)

```
mainHistory[couleur][coup] << bonus
lowPlyHistory[ply][coup] << bonus × 714 / 1024     (si ply < 5)
update_continuation_histories(bonus × 898 / 1024)
pawnHistory[clé][pièce][dest] << bonus × (bonus > 0 ? 967 : 535) / 1024
```

### update_continuation_histories (détail)

```
Poids par profondeur de continuation :
  ply 1 : 1106
  ply 2 : 705
  ply 3 : 316
  ply 4 : 572
  ply 5 : 126
  ply 6 : 427

Multiplicateurs CMHC (Counter-Move History Continuity) :
  [87, 94, 106, 118, 114, 128, 128]

Pour chaque continuation i (1 à 6) :
    valeur_existante = contHist[i][pièce][destination]
    index_CMHC = clamp(valeur_existante / (D/6) + 3, 0, 6)
    multiplicateur = CMHCMultipliers[index_CMHC]

    contHist[i][pièce][dest] << (bonus × poids[i] × multiplicateur / 131072) + 82 × (i < 2)
```

Le multiplicateur CMHC amplifie les bonus pour les coups dont l'historique est déjà positif (cohérent) et les atténue pour les coups dont l'historique est négatif.

## Mise à jour lors d'un fail-low

Quand aucun coup n'améliore alpha :

```
bonusScale = -227
           - statScore_parent / 101
           + min(58 × profondeur, 488)
           + 172 × (moveCount_parent > 8)
           + 150 × (pas en échec ET bestValue <= eval - 113)
           + 154 × (adversaire pas en échec ET bestValue <= -eval_adversaire - 68)
bonusScale = max(bonusScale, 0)

scaledBonus = min(137 × profondeur - 79, 1394) × bonusScale

contHist du coup_précédent << scaledBonus × 222 / 16384
mainHistory[adversaire][coup_précédent] << scaledBonus × 221 / 32768
pawnHistory << scaledBonus × 286 / 8192
```

## Historique de différence d'évaluation

Après chaque coup calme de l'adversaire, le moteur calcule la différence d'évaluation :
```
evalDiff = clamp(-(eval_adversaire + eval_nous), -213, 175) + 59

mainHistory[adversaire][coup_précédent] << evalDiff × 10
pawnHistory[pièce_précédente][case_précédente] << evalDiff × 13
```

Cela capture le fait que si un coup de l'adversaire fait baisser l'évaluation (pour lui), c'était un mauvais coup.

## TTMoveHistory

Compteur simple qui suit la qualité du coup TT :
```
Lors d'un cutoff :
    Si meilleur_coup == coup_TT : ttMoveHistory << 804
    Sinon : ttMoveHistory << -860
```

Cette valeur influence les marges d'extension singulière.
