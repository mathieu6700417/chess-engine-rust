# Algorithme de Recherche

## Architecture générale

```
approfondissement_itératif()
  pour chaque profondeur croissante (1 à MAX_PLY=246) :
    fenêtre d'aspiration
    search<Root>(alpha, beta, profondeur)
      ├── [1] Consultation TT
      ├── [2] Probe tablebases
      ├── [3] Évaluation statique + correction
      ├── [4] Razoring
      ├── [5] Futilité statique
      ├── [6] Null move pruning
      ├── [7] IIR
      ├── [8] ProbCut
      ├── [9] Small ProbCut
      ├── Boucle des coups :
      │     [10] Futilité / SEE / historique pruning
      │     [11] Extension singulière
      │     [12] Jouer le coup
      │     [13] LMR
      │     [14] Re-recherche si nécessaire
      │     [15] Annuler le coup
      │     [16] Mise à jour alpha/beta, cutoff
      ├── [17] Mise à jour TT
      └── [18] Mise à jour historiques + correction
    vérification du temps
```

---

## Approfondissement itératif

Le moteur cherche successivement à profondeur 1, 2, 3, etc. jusqu'à MAX_PLY (246) ou jusqu'à ce que le temps soit écoulé.

Chaque itération bénéficie des résultats de la précédente via la table de transposition (le meilleur coup trouvé à l'itération N est cherché en premier à l'itération N+1).

### Profondeur ajustée en cas de fail-high

Si la fenêtre d'aspiration échoue en fail-high, la profondeur de recherche est réduite :
```
profondeur_ajustée = max(1, rootDepth - failedHighCnt - 3 × (searchAgainCounter + 1) / 4)
```

## Fenêtres d'aspiration

À partir de la deuxième itération, la fenêtre [alpha, beta] est centrée sur le score moyen des itérations précédentes :

```
delta = 5 + (threadIdx % 8) + |meanSquaredScore| / 9968
alpha = max(score_moyen - delta, -VALUE_INFINITE)
beta  = min(score_moyen + delta, VALUE_INFINITE)
```

L'**optimisme** est aussi calculé depuis le score moyen :
```
optimism[nous]  = 142 × score_moyen / (|score_moyen| + 86)
optimism[adversaire] = -optimism[nous]
```

### Élargissement

Si le score sort de la fenêtre :
- **Fail-low** (score <= alpha) : `alpha = max(score - delta, -INF)`, réinitialiser failedHighCnt
- **Fail-high** (score >= beta) : `alpha = max(beta - delta, alpha)`, `beta = min(score + delta, INF)`, incrémenter failedHighCnt
- Dans les deux cas : `delta = delta + delta / 3` (élargissement d'un tiers)

---

## Alpha-Beta PVS

### Types de noeuds

| Type | Description | Fenêtre |
|------|-------------|---------|
| Root | Racine de l'arbre | Complète |
| PV | Noeud de la variation principale | Complète [alpha, beta] |
| NonPV | Noeud hors PV | Nulle [alpha, alpha+1] |

Distinction supplémentaire :
- **cutNode** : noeud où on s'attend à un cutoff (le parent est un allNode).
- **allNode** : `NOT(PvNode OR cutNode)` — noeud où on s'attend à ce qu'aucun coup ne dépasse alpha.

### Mate Distance Pruning

Les bornes sont resserrées selon le mat le plus court possible :
```
alpha = max(mated_in(ply), alpha)
beta  = min(mate_in(ply + 1), beta)
si alpha >= beta : retourner alpha
```

---

## Élagage avant la boucle des coups

### Évaluation statique et correction

L'évaluation brute est corrigée par les historiques de correction :
```
eval_corrigée = clamp(eval_brute + correction_value / 131072,
                      VALUE_TB_LOSS_IN_MAX_PLY + 1,
                      VALUE_TB_WIN_IN_MAX_PLY - 1)
```

Où `correction_value` est une somme pondérée (voir doc heuristiques pour les poids).

**Drapeaux d'amélioration** :
```
improving = eval_statique > eval_statique_il_y_a_2_demi_coups
opponentWorsening = eval_statique > -(eval_statique_il_y_a_1_demi_coup)
```

**Ajustements de profondeur avant la boucle** :
```
si réduction_précédente >= 3 ET NOT opponentWorsening :
    profondeur += 1
si réduction_précédente >= 2 ET profondeur >= 2 ET eval_statique + eval_adversaire > 188 :
    profondeur -= 1
```

### Razoring

```
Condition : noeud NonPV ET eval < alpha - 507 - 312 × profondeur²
Action : retourner directement le résultat de la quiescence
```

Si la position est très en dessous d'alpha, même une tactique favorable ne suffira probablement pas.

### Futilité statique (du noeud)

```
marge_futilité(d) = mult × d
                  - (2661 × improving + 355 × opponentWorsening) × mult / 1024
                  + |correction_value| / 176900

où mult = 77 - 22 × (pas_de_hit_TT)
```

```
Condition : pas ttPv ET profondeur < 16 ET eval - marge_futilité(profondeur) >= beta
            ET eval >= beta ET (pas de coup TT OU capture TT)
            ET beta n'est pas un score de perte ET eval n'est pas un score de gain
Action : retourner (2 × beta + eval) / 3
```

### Null Move Pruning

Passer son tour et chercher avec une profondeur réduite :

```
Condition : cutNode
            ET eval >= beta - 17 × profondeur - 50 × improving + 359
            ET pas de coup exclu
            ET matériel_non_pion > 0
            ET ply >= nmpMinPly
            ET beta n'est pas un score de perte

Réduction : R = 7 + profondeur / 3

Recherche : score = -search<NonPV>(beta - 1, beta, profondeur - R, false)

Si score >= beta ET score n'est pas un gain forcé :
    Si nmpMinPly est actif OU profondeur < 16 : retourner score
    Sinon : vérification — chercher sans null move à profondeur réduite
        nmpMinPly = ply + 3 × (profondeur - R) / 4
        score_vérif = search<NonPV>(beta - 1, beta, profondeur - R, false)
        nmpMinPly = 0
        Si score_vérif >= beta : retourner score original
```

Le null move n'est pas utilisé en echec ni quand le camp actif n'a que des pions.

### Internal Iterative Reduction (IIR)

```
Condition : pas allNode ET profondeur >= 6 ET pas de coup TT ET réduction_précédente <= 3
Action : profondeur -= 1
```

### ProbCut

```
probCutBeta = beta + 229 - 63 × improving
probCutDepth = profondeur - 4

Condition : profondeur >= 3 ET beta pas décisif
            ET (pas de valeur TT valide OU valeur_TT < probCutBeta)

Pour chaque capture dont SEE >= probCutBeta - eval :
    score = -quiescence(-probCutBeta, -probCutBeta + 1)
    si score >= probCutBeta ET probCutDepth > 0 :
        score = -search<NonPV>(-probCutBeta, -probCutBeta + 1, probCutDepth, NOT cutNode)
    si score >= probCutBeta :
        écrire dans TT
        retourner score - (probCutBeta - beta)
```

### Small ProbCut

```
probCutBeta = beta + 416

Condition : (borne_TT contient BOUND_LOWER) ET profondeur_TT >= profondeur - 4
            ET valeur_TT >= probCutBeta
            ET beta pas décisif ET valeur_TT pas décisive
Action : retourner probCutBeta
```

---

## Élagage dans la boucle des coups

Condition globale : pas de noeud racine, matériel non-pion > 0, bestValue pas un score de perte.

### Futilité par nombre de coups

```
si moveCount >= (3 + profondeur²) / (2 - improving) :
    arrêter de générer les coups calmes
```

### Pruning des captures

```
lmrDepth = newDepth - réduction / 1024

Si pas d'échec ET lmrDepth < 7 :
    futilityValue = eval + 235 + 211 × lmrDepth + valeur_pièce_capturée + 126 × captHist / 1024
    Si futilityValue <= alpha : passer au coup suivant

SEE pruning des captures :
    marge = max(185 × profondeur + captHist / 28, 0)
    Si NOT see_ge(coup, -marge) : passer au coup suivant
```

### Pruning des coups calmes

```
historique = contHist[0] + contHist[1] + pawnHistory

Si historique < -3826 × profondeur : passer au coup suivant

historique += 73 × mainHistory / 32
lmrDepth += historique / 2917

futilityValue = eval + 42 + 157 × (pas_de_meilleur_coup) + 120 × lmrDepth
              + 86 × (eval > alpha)

Si pas en échec ET lmrDepth < 13 ET futilityValue <= alpha :
    mettre à jour bestValue si applicable
    passer au coup suivant

SEE pruning des coups calmes :
    Si NOT see_ge(coup, -25 × lmrDepth²) : passer au coup suivant
```

---

## Extensions

### Extension singulière

```
Condition : pas racine ET coup == coup_TT ET pas de coup exclu
            ET profondeur >= 6 + ttPv
            ET valeur_TT valide ET pas décisive
            ET borne_TT contient BOUND_LOWER
            ET profondeur_TT >= profondeur - 3
            ET pas de shuffling

singularBeta = valeur_TT - (58 + 67 × (ttPv ET pas PvNode)) × profondeur / 57
singularDepth = newDepth / 2

Exclure le coup TT, chercher tous les autres :
    score = search<NonPV>(singularBeta - 1, singularBeta, singularDepth, cutNode)

Si score < singularBeta :  [le coup TT est singulier]
    corrValAdj = |correction_value| / 220870
    doubleMargin = -4 + 213 × PvNode - 196 × (pas capture TT) - corrValAdj
                 - 943 × ttMoveHistory / 123477 - (ply > rootDepth) × 45
    tripleMargin = 73 + 324 × PvNode - 229 × (pas capture TT) + 87 × ttPv - corrValAdj
                 - (ply > rootDepth) × 50

    extension = 1 + (score < singularBeta - doubleMargin) + (score < singularBeta - tripleMargin)
    profondeur += 1

Sinon si score >= beta ET score pas décisif :  [multi-cut]
    pénaliser ttMoveHistory de max(-394 - 105 × profondeur, -3692)
    retourner score

Sinon si valeur_TT >= beta :  [extension négative forte]
    extension = -3

Sinon si cutNode :  [extension négative modérée]
    extension = -2
```

### Détection de shuffling

Un coup est considéré comme du shuffling si :
- Ce n'est pas une capture.
- Le compteur rule50 >= 11.
- Le compteur pliesFromNull > 6 et ply >= 19.
- La pièce revient sur la case qu'elle occupait il y a 2 coups, et cette case est celle d'où partait le coup d'il y a 4 coups (mouvement de va-et-vient).

---

## Late Move Reductions (LMR)

### Table de réductions

Précalculée au démarrage :
```
reductions[i] = entier(2809 / 128.0 × ln(i))    pour i >= 1
reductions[0] = 0
```

### Formule de réduction de base

```
r = reductions[profondeur] × reductions[moveCount]
  - delta × 576 / rootDelta
  + (NOT improving) × reductions[profondeur] × reductions[moveCount] × 217 / 512
  + 1182
```

Où `delta = beta - alpha` et `rootDelta` est la largeur de la fenêtre d'aspiration à la racine.

### Ajustements (après le coup joué)

```
Si ttPv :
    r -= 2823 + PvNode × 1013 + (valeur_TT > alpha) × 910
       + (profondeur_TT >= profondeur) × (933 + cutNode × 979)

r += 690                                    // offset de base
r -= moveCount × 70                         // coups précoces moins réduits
r -= |correction_value| / 26878             // correction haute → moins réduit

Si cutNode :
    r += 3582 + 1015 × (pas de coup TT)    // forte augmentation en noeud cut

Si capture TT :
    r += 1075                               // augmentation si coup TT est capture

Si cutoffCnt du fils > 1 :
    r += 249 + 1073 × (cutoffCnt > 2) + 1064 × allNode

Si coup == coup TT :
    r -= 2069                               // forte diminution pour le coup TT

// Score statistique (pour captures) :
statScore = 892 × valeur_pièce_capturée / 128 + captureHistory

// Score statistique (pour coups calmes) :
statScore = 2 × mainHistory + contHist[0] + contHist[1]

r -= statScore × 454 / 4096                // historique bon → moins réduit

Si allNode :
    r += r × 276 / (256 × profondeur + 254)  // augmentation proportionnelle
```

### Profondeur réduite finale

```
d = max(1, min(newDepth - r / 1024, newDepth + 2)) + PvNode
```

La division par 1024 convertit la réduction (stockée en millièmes) en demi-coups. L'extension maximale au-delà de newDepth est de +2. Les noeuds PV reçoivent +1 supplémentaire.

### Re-recherche

```
Si profondeur >= 2 ET moveCount > 1 :
    Chercher avec profondeur réduite d et fenêtre nulle
    Si résultat > alpha :
        doDeeperSearch = (d < newDepth) ET (résultat > bestValue + 50)
        doShallowerSearch = (résultat < bestValue + 9)
        newDepth += doDeeperSearch - doShallowerSearch
        Si newDepth > d :
            Re-recherche à profondeur complète, fenêtre nulle
```

### PVS (fenêtre complète)

```
Si PvNode ET (moveCount > 1 OU résultat > alpha) :
    Recherche avec fenêtre complète [alpha, beta] à profondeur newDepth
```

---

## Quiescence

Quand la profondeur tombe à 0, la recherche continue uniquement avec les captures.

### Stand-pat

L'évaluation statique sert de score plancher :
```
bestValue = eval_statique
Si bestValue >= beta :
    Si bestValue pas décisif : bestValue = (bestValue + beta) / 2
    retourner bestValue
Si bestValue > alpha : alpha = bestValue
```

### Base de futilité

```
futilityBase = eval_statique + 351
```

### Pruning des captures en quiescence

```
Si pas d'échec ET destination ≠ case_précédente ET futilityBase pas un score de perte
   ET type != PROMOTION :
    Si moveCount > 2 : passer au coup suivant
    futilityValue = futilityBase + valeur_pièce_sur_destination
    Si futilityValue <= alpha : mettre à jour bestValue, passer
    Si NOT see_ge(coup, alpha - futilityBase) : mettre à jour bestValue, passer

Si pas une capture : passer

SEE pruning : Si NOT see_ge(coup, -72) : passer
```

---

## Mise à jour après cutoff

### Écriture TT

Le score, le coup, la profondeur, la borne et l'évaluation sont sauvegardés dans la TT.

### Ajustement du score final

```
Si bestValue >= beta ET pas décisif :
    bestValue = (bestValue × profondeur + beta) / (profondeur + 1)
```

### Compteur de cutoffs

```
cutoffCnt += (extension < 2) OU PvNode
```

### Historique de correction

Si la recherche a trouvé un score différent de l'évaluation statique, les historiques de correction sont mis à jour (voir doc dédiée).
