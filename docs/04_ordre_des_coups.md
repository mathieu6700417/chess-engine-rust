# Ordre des Coups

## Pourquoi c'est crucial

L'efficacité de l'alpha-beta dépend directement de l'ordre des coups. Si le meilleur coup est cherché en premier, l'élagage est maximal. Stockfish investit un effort considérable dans le tri.

## Génération par étapes

Plutôt que de générer et trier tous les coups, le moteur procède par **étapes**. Si un cutoff se produit à une étape précoce, les étapes suivantes ne sont jamais exécutées.

### Étapes en recherche normale

```
1. MAIN_TT        → Le coup de la table de transposition
2. CAPTURE_INIT   → Générer toutes les captures, les scorer
3. GOOD_CAPTURE   → Captures dont SEE >= -score/18 (bonnes captures)
4. QUIET_INIT     → Générer tous les coups calmes, les scorer
5. GOOD_QUIET     → Coups calmes avec score > -14000
6. BAD_CAPTURE    → Captures rejetées à l'étape 3 (mauvais SEE)
7. BAD_QUIET      → Coups calmes avec score <= -14000
```

### Étapes en échec (évasions)

```
1. EVASION_TT     → Coup TT
2. EVASION_INIT   → Générer et scorer toutes les évasions
3. EVASION        → Retourner les évasions triées
```

### Étapes pour ProbCut

```
1. PROBCUT_TT     → Coup TT
2. PROBCUT_INIT   → Générer captures
3. PROBCUT        → Captures dont SEE >= seuil
```

### Étapes en quiescence

```
1. QSEARCH_TT     → Coup TT
2. QCAPTURE_INIT  → Générer captures
3. QCAPTURE       → Retourner les captures triées
```

## Score des captures

```
score = historique_captures[pièce_capturante][case_destination][type_pièce_capturée]
      + 7 × valeur_pièce_capturée
```

Le facteur 7 sur la valeur de la pièce capturée domine largement : capturer une dame (7 × 2538 = 17766) est toujours essayé avant un pion (7 × 208 = 1456). L'historique ajuste l'ordre entre captures de même valeur.

### Seuil de bonne capture

Une capture est "bonne" si son SEE dépasse un seuil proportionnel à son score :
```
bonne_capture = see_ge(coup, -score_du_coup / 18)
```

Les captures qui échouent ce test sont mises de côté dans une liste de "mauvaises captures" pour plus tard.

## Score des coups calmes

Le score composite agrège 7 sources d'information :

```
score  = 2 × mainHistory[couleur][coup]
       + 2 × pawnHistory[clé_pions][pièce][destination]
       + contHist[0][pièce][destination]     // coup parent (1 demi-coup avant)
       + contHist[1][pièce][destination]     // coup grand-parent (2 demi-coups)
       + contHist[2][pièce][destination]     // 3 demi-coups avant
       + contHist[3][pièce][destination]     // 4 demi-coups avant
       + contHist[5][pièce][destination]     // 6 demi-coups avant

// Bonus échec
score += (case_destination est une case d'échec ET see_ge(coup, -75)) × 16384

// Bonus/pénalité menaces
v = 20 × (pièce_menacée_sur_source - pièce_menacée_sur_destination)
score += valeur_pièce × v

// Historique de faible profondeur (si ply < 5)
score += 8 × lowPlyHistory[ply][coup] / (1 + ply)
```

### Seuil de bon coup calme

```
bon_calme = score > -14000
```

Les coups calmes sous ce seuil sont relégués à l'étape BAD_QUIET.

## Score des évasions

```
si c'est une capture :
    score = valeur_pièce_capturée + 268435456     // (1 << 28, garantit que les captures passent en premier)
sinon :
    score = mainHistory[couleur][coup] + contHist[0][pièce][destination]
```

## Tri

Le tri utilise un **tri par insertion partiel** : seuls les coups au-dessus d'un seuil sont triés, les autres restent en vrac.

```
pour chaque coup P après le début :
    si P.score >= seuil :
        insérer P à sa position triée parmi les coups déjà triés
    sinon :
        laisser en place (non trié)
```

Le seuil pour les coups calmes est :
```
seuil_tri = -3560 × profondeur
```

Cela signifie qu'à faible profondeur, presque aucun coup n'est trié (peu importe l'ordre quand la recherche est superficielle), tandis qu'à grande profondeur, le tri est plus sélectif.

## Skip des coups calmes

Si le nombre de coups essayés dépasse le seuil de futilité par nombre de coups, les coups calmes restants ne sont plus générés du tout (`skip_quiet_moves()`). Cela évite non seulement de les chercher, mais même de les générer et scorer.
