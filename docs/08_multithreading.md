# Multi-Threading (Lazy SMP)

## Principe

Chaque thread exécute **la même recherche indépendamment** depuis la racine. La seule coordination passe par la **table de transposition partagée** et quelques tables d'historique partagées. Il n'y a pas de répartition explicite du travail.

## Diversification

Pour que les threads divergent naturellement :
- La **fenêtre d'aspiration** initiale varie : `delta = 5 + (threadIdx % 8) + ...`
- Les **historiques privés** (mainHistory, captureHistory, continuationHistory) divergent rapidement car chaque thread fait des découvertes différentes.
- Les différences de timing créent une divergence supplémentaire.

## Données partagées vs privées

| Partagé entre threads | Privé à chaque thread |
|---|---|
| Table de transposition (lock-free) | ButterflyHistory (mainHistory) |
| PawnHistory (atomique) | CapturePieceToHistory |
| CorrectionHistories (atomiques) | ContinuationHistory [2][2] |
| Drapeau d'arrêt (atomique) | LowPlyHistory |
| | TTMoveHistory |
| | Pile de recherche (Stack) |
| | Accumulateur NNUE |

Les tables partagées utilisent des **StatsEntry atomiques** pour les mises à jour concurrentes.

## Sélection du meilleur thread

À la fin de la recherche, le meilleur coup est déterminé par un **vote pondéré** :

### Formule de vote

```
Pour chaque thread T :
    poids_vote(T) = (score_T - score_minimum + 14) × profondeur_complétée_T

Pour chaque coup C :
    votes[C] = somme des poids_vote de tous les threads dont le meilleur coup est C
```

Le coup avec le plus de votes gagne.

### Cas spéciaux

1. **Mat trouvé** : un thread qui a prouvé un mat l'emporte. En cas de mats multiples, le mat le plus court gagne.
2. **Perte forcée** : un thread avec un score de perte l'emporte sur un thread avec un score de perte plus élevé (mat le plus lointain préféré).
3. **PV tronquée** : si la PV d'un thread candidat contient 2 coups ou moins, il faut que son poids de vote soit strictement meilleur (pas juste égal).

### Score minimum

```
score_minimum = min(score de tous les threads pour leur meilleur coup)
```

L'ajout de 14 au numérateur du poids garantit que même un thread avec le score minimum contribue positivement.

## Thread principal

Le thread 0 est spécial :
- C'est le seul avec un **SearchManager** (les autres ont un NullSearchManager).
- Il gère le temps (check_time) et communique avec l'interface UCI.
- Il décide quand arrêter via le drapeau atomique `threads.stop`.
- Il attend la fin de tous les workers avant d'annoncer le meilleur coup.

## Cycle de vie d'une recherche

```
1. Le thread principal reçoit "go" via UCI
2. Il prépare la position et les limites
3. Il réveille tous les workers (condition_variable)
4. Tous les threads (y compris le principal) exécutent iterative_deepening()
5. Le thread principal vérifie le temps périodiquement
6. Quand le temps est écoulé : threads.stop = true
7. Tous les workers s'arrêtent en vérifiant ce drapeau
8. Le thread principal attend que tous les workers aient fini
9. get_best_thread() détermine le meilleur coup par vote
10. Le meilleur coup est envoyé via UCI
```

## Support NUMA

Sur les systèmes multi-socket (Non-Uniform Memory Access) :

### Détection

Le moteur détecte automatiquement la topologie NUMA du système (via les API OS : sched_getaffinity sur Linux, processor groups sur Windows).

### Binding

Chaque thread est lié à un noeud NUMA spécifique via l'affinité de thread. Politique configurable via l'option UCI `NumaPolicy` :

| Valeur | Comportement |
|--------|-------------|
| `auto` | Binding si le système le recommande |
| `none` | Pas de binding |
| `system` | Utiliser la politique système |

### Réplication des données

Les tables partagées (PawnHistory, CorrectionHistories) sont **répliquées sur chaque noeud NUMA**. Chaque thread accède à la copie locale de son noeud, éliminant les accès mémoire inter-socket coûteux.

La TT reste unique et globale (trop grande pour être répliquée).

## Nombre de threads

| Paramètre | Valeur |
|-----------|--------|
| Défaut | 1 |
| Minimum | 1 |
| Maximum | max(1024, 4 × nombre_de_coeurs_hardware) |
| Option UCI | `Threads` |
