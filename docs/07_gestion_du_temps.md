# Gestion du Temps

## Allocation initiale

Au début de chaque recherche, deux durées sont calculées :
- **optimumTime** : durée idéale. On s'arrête après une itération si ce temps est dépassé.
- **maximumTime** : durée absolue. La recherche est interrompue immédiatement.

### Temps disponible

```
timeLeft = max(1, temps_restant + (incrément × (centiMTG - 100) - overhead × (200 + centiMTG)) / 100)
```

Où `overhead` est l'option UCI "Move Overhead" (défaut 10ms).

### Horizon des coups (centiMTG)

Si `movestogo` est spécifié :
```
centiMTG = min(movestogo × 100, 5000)
```

Sinon :
```
centiMTG = 5051
```

En temps très court (< 1 seconde) :
```
centiMTG = entier(temps_restant_scalé × 5.051)
```

### Sans movestogo (contrôle de temps libre)

```
logTimeInSec = log10(temps_restant_scalé / 1000)

originalTimeAdjust = 0.3128 × log10(timeLeft) - 0.4354    (calculé une seule fois par partie)

optConstant = min(0.0032116 + 0.000321123 × logTimeInSec, 0.00508017)
maxConstant = max(3.3977 + 3.03950 × logTimeInSec, 2.94761)

optScale = min(0.0121431 + (ply + 2.94693)^0.461073 × optConstant,
               0.213035 × temps_restant / timeLeft)
         × originalTimeAdjust

maxScale = min(6.67704, maxConstant + ply / 11.9847)
```

### Avec movestogo

```
optScale = min((0.88 + ply / 116.4) / (centiMTG / 100),
               0.88 × temps_restant / timeLeft)

maxScale = 1.3 + 0.11 × (centiMTG / 100)
```

### Calcul final

```
optimumTime = entier(optScale × timeLeft)
maximumTime = entier(min(0.825179 × temps_restant - overhead, maxScale × optimumTime)) - 10
```

### Ponder

Si l'option Ponder est active :
```
optimumTime += optimumTime / 4    (bonus de 25%)
```

## Ajustement dynamique

Pendant la recherche, le temps est ajusté en continu après chaque itération.

### Score en chute (fallingEval)

```
fallingEval = (11.85 + 2.24 × (score_moyen_précédent - score_actuel)
             + 0.93 × (score_itération_précédente - score_actuel)) / 100
fallingEval = clamp(fallingEval, 0.57, 1.70)
```

- Score stable → fallingEval ≈ 0.57 → temps réduit
- Score en chute → fallingEval → 1.70 → temps prolongé

### Stabilité du meilleur coup (timeReduction)

```
k = 0.51
center = profondeur_dernier_changement_meilleur_coup + 12.15
timeReduction = 0.66 + 0.85 / (0.98 + exp(-k × (profondeur_complétée - center)))
```

C'est une sigmoïde : plus le meilleur coup est stable depuis longtemps, plus timeReduction est élevée, ce qui réduit le temps.

### Facteur de réduction

```
réduction = (1.43 + timeReduction_précédente) / (2.28 × timeReduction)
```

### Instabilité du meilleur coup

```
instabilité = 1.02 + 2.14 × total_changements / nombre_de_threads
```

### Effort concentré

```
nodesEffort = noeuds_meilleur_coup × 100000 / noeuds_totaux
effort = (nodesEffort >= 93340) ? 0.76 : 1.0
```

Si plus de 93.3% des noeuds sont sur le meilleur coup, on peut s'arrêter plus tôt.

### Temps total ajusté

```
totalTime = optimumTime × fallingEval × réduction × instabilité × effort
```

### Coup unique

```
Si un seul coup légal : totalTime = min(502, totalTime)
```

### Décision d'arrêt

```
Si temps_écoulé > min(totalTime, maximumTime) :
    arrêter la recherche

Si temps_écoulé <= totalTime × 0.50 :
    autoriser une nouvelle itération d'approfondissement
```

## Vérification périodique

Le temps n'est vérifié que tous les **512 noeuds** (ou `min(512, nodes_limit / 1024)` en mode limité). Un compteur est décrémenté à chaque noeud ; le temps réel n'est consulté que quand le compteur atteint zéro.

## Mode noeuds-comme-temps

Si l'option `nodestime` est non-nulle, les noeuds remplacent les millisecondes :
```
temps_en_noeuds = nodestime × temps_en_ms
incrément_en_noeuds = nodestime × incrément_en_ms
overhead_en_noeuds = nodestime × overhead_en_ms
```

Ce mode permet des benchmarks déterministes indépendants de la vitesse du processeur.

## Valeurs initiales du gestionnaire de temps

| Paramètre | Valeur initiale |
|-----------|----------------|
| bestPreviousAverageScore | VALUE_INFINITE |
| previousTimeReduction | 0.85 |
| bestPreviousScore | VALUE_INFINITE |
| originalTimeAdjust | -1 (calculé à la première utilisation) |
