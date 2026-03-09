# Représentation du Plateau

## Bitboards

Stockfish représente l'échiquier avec des **bitboards** : des entiers de 64 bits où chaque bit correspond à une case (bit 0 = A1, bit 63 = H8). Un bit à 1 signifie qu'une pièce ou une propriété est présente sur cette case.

Le moteur maintient simultanément :
- Un bitboard par type de pièce (pion, cavalier, fou, tour, dame, roi) — tableau de 8 entrées indexé par `PieceType` (0 à 7).
- Un bitboard par couleur (blanc, noir) — tableau de 2 entrées.
- Un tableau pièce-par-case de 64 entrées qui donne directement quelle pièce occupe chaque case (ou `NO_PIECE`).

Pour savoir où sont les cavaliers blancs : `bitboard_cavaliers AND bitboard_blancs`.

### Opérations de base

- `popcount(bb)` : nombre de bits à 1 (nombre de pièces).
- `lsb(bb)` : index du bit de poids le plus faible (première pièce trouvée).
- `pop_lsb(bb)` : retourne le lsb et l'efface du bitboard.
- `more_than_one(bb)` = `bb AND (bb - 1)` ≠ 0 : vrai si plus d'une pièce.

### Décalages directionnels

Les décalages de bitboard permettent de "déplacer" toutes les pièces d'un type en une opération :

| Direction | Décalage | Masque anti-débordement |
|-----------|----------|------------------------|
| NORD | +8 | aucun |
| SUD | -8 | aucun |
| EST | +1 | exclure colonne H |
| OUEST | -1 | exclure colonne A |
| NORD-EST | +9 | exclure colonne H |
| NORD-OUEST | +7 | exclure colonne A |
| SUD-EST | -7 | exclure colonne H |
| SUD-OUEST | -9 | exclure colonne A |

## Tables précalculées

Au démarrage, le moteur initialise plusieurs tables de lookup :

| Table | Dimensions | Contenu |
|-------|------------|---------|
| `SquareDistance` | 64 × 64 | Distance de Tchebychev (distance "roi") entre chaque paire de cases |
| `BetweenBB` | 64 × 64 | Cases strictement entre deux cases alignées (0 si pas alignées) |
| `LineBB` | 64 × 64 | Ligne entière passant par deux cases (rangée, colonne ou diagonale) |
| `RayPassBB` | 64 × 64 | Rayon partant d'une case et passant par une autre (pour la logique de clouage) |
| `PseudoAttacks` | [type_pièce][case] | Attaques de chaque pièce sur un échiquier vide (compile-time) |
| `PawnAttacks` | [couleur][case] | Attaques de pion par couleur et case (compile-time) |
| `PopCnt16` | 65 536 | Popcount précalculé pour chaque valeur 16 bits |

## Magic Bitboards

### Problème

Les fous, tours et dames sont des pièces "glissantes" dont les attaques dépendent des pièces bloquant le chemin. On ne peut pas les précalculer simplement car l'occupation du plateau varie.

### Solution

On précalcule **toutes les configurations d'attaque possibles** dans une grande table indexée par la case et l'occupation pertinente.

Pour chaque case, une structure `Magic` contient :
- `mask` : bitboard des cases pertinentes pour le blocage (les bords sont exclus car ils ne changent pas le résultat).
- `attacks` : pointeur vers la sous-table d'attaques précalculées pour cette case.
- `magic` : nombre "magique" de 64 bits (utilisé seulement sans PEXT).
- `shift` : décalage à droite (utilisé seulement sans PEXT).

### Algorithme de lookup

Pour obtenir les attaques d'une tour sur la case S avec une occupation OCC :

**Avec PEXT (extraction parallèle de bits, BMI2)** :
```
index = pext(OCC, mask[S])
attaques = table_attaques[S][index]
```

**Sans PEXT (multiplication magique)** :
```
index = ((OCC AND mask[S]) × magic[S]) >> shift[S]
attaques = table_attaques[S][index]
```

La multiplication magique "compresse" les bits pertinents de l'occupation en un index compact. Le nombre magique est spécifique à chaque case et trouvé par recherche au démarrage.

### Tailles des tables

| Pièce | Nombre d'entrées | Taille approximative |
|-------|-------------------|---------------------|
| Tour | 102 400 (0x19000) | ~800 Ko |
| Fou | 5 248 (0x1480) | ~41 Ko |

### Initialisation des magiques

Pour chaque case S :
1. Calculer `mask` = attaques glissantes depuis S sur échiquier vide, sans les bords.
2. Calculer `shift` = 64 - popcount(mask).
3. Énumérer toutes les sous-ensembles possibles de `mask` via la technique du carry-rippler : `b = (b - mask) AND mask`.
4. Pour chaque sous-ensemble, calculer les attaques réelles par simulation.
5. **Avec PEXT** : l'index est directement `pext(occupation, mask)`, pas besoin de magic.
6. **Sans PEXT** : trouver un magic par essais aléatoires :
   - Générer un candidat tel que `popcount((candidat × mask) >> 56) >= 6`.
   - Vérifier qu'il n'y a aucune collision (deux occupations différentes menant au même index avec des attaques différentes).
   - Utiliser un système d'époques pour éviter de réinitialiser la table à chaque candidat raté.

## Hachage Zobrist

### Principe

Chaque position est identifiée par une clé de 64 bits calculée par XOR de nombres aléatoires.

### Tables de clés Zobrist

| Table | Dimensions | Rôle |
|-------|------------|------|
| `psq` | 16 × 64 | Un nombre aléatoire par (pièce, case) |
| `enpassant` | 8 | Un nombre par colonne d'en passant |
| `castling` | 16 | Un nombre par combinaison de droits de roque |
| `side` | 1 | Nombre pour le trait (XOR quand c'est aux noirs) |
| `noPawns` | 1 | Marqueur spécial (pas de pions) |

Tous les nombres sont générés avec un PRNG de type LCG initialisé avec la graine **1070372**. La formule du PRNG est :
```
état = état × 6364136223846793005 + 1442695040888963407
```

### Mise à jour incrémentale

Quand un coup est joué, la clé est mise à jour par XOR :
```
clé ^= psq[pièce][case_départ]      // retirer la pièce de la source
clé ^= psq[pièce][case_arrivée]     // ajouter la pièce à la destination
clé ^= side                          // changer le trait
```

Pour une capture, on ajoute : `clé ^= psq[pièce_capturée][case_capture]`.
Pour les droits de roque : `clé ^= castling[anciens_droits] ^ castling[nouveaux_droits]`.
Pour l'en passant : `clé ^= enpassant[ancienne_colonne] ^ enpassant[nouvelle_colonne]`.

### Clés multiples

Stockfish maintient **six clés Zobrist** simultanément, chacune mise à jour incrémentalement :

| Clé | Indexe | Modifiée quand |
|-----|--------|----------------|
| `key` | Table de transposition | Toute modification |
| `pawnKey` | Historique des pions | Mouvement/capture de pion |
| `materialKey` | - | Capture ou promotion |
| `minorPieceKey` | Correction pièces mineures | Mouvement cavalier/fou |
| `nonPawnKey[WHITE]` | Correction non-pion blanc | Mouvement de pièce non-pion blanche |
| `nonPawnKey[BLACK]` | Correction non-pion noir | Mouvement de pièce non-pion noire |

## État de la position (StateInfo)

Chaque coup crée un nouvel état empilé. L'état contient :

**Partie copiée de l'état précédent** (copie rapide par memcpy) :
- `materialKey`, `pawnKey`, `minorPieceKey`, `nonPawnKey[2]`
- `nonPawnMaterial[2]` : matériel non-pion par couleur (en unités internes)
- `castlingRights` : droits de roque (4 bits)
- `rule50` : compteur de la règle des 50 coups
- `pliesFromNull` : demi-coups depuis le dernier coup nul
- `epSquare` : case d'en passant (ou SQ_NONE)

**Partie recalculée après le coup** :
- `key` : clé Zobrist complète
- `checkersBB` : bitboard des pièces donnant échec
- `previous` : pointeur vers l'état précédent
- `blockersForKing[2]` : pièces clouées par couleur
- `pinners[2]` : pièces clouantes par couleur
- `checkSquares[8]` : pour chaque type de pièce, les cases depuis lesquelles elle donnerait échec
- `capturedPiece` : pièce capturée (pour l'annulation)
- `repetition` : distance en demi-coups jusqu'à la dernière répétition (0 si aucune, négatif si >= 3 répétitions)

## Détection des répétitions

### Méthode directe

Après chaque coup, le moteur parcourt l'historique des états en remontant de 2 en 2 (même camp) jusqu'à min(rule50, pliesFromNull). Si une clé Zobrist identique est trouvée, la position est une répétition. La distance est stockée dans `repetition`.

### Hachage coucou (Cuckoo Hashing)

Pour détecter les répétitions à venir (avant qu'elles ne se produisent), Stockfish utilise une table de hachage coucou de **8 192 entrées**.

**Construction** : Pour chaque pièce non-pion et chaque paire de cases (s1, s2) telles que la pièce attaque s2 depuis s1, on stocke la clé `psq[pièce][s1] XOR psq[pièce][s2] XOR side` dans la table. Cela représente le changement de clé Zobrist causé par le déplacement de cette pièce. Total : 3 668 entrées.

**Deux fonctions de hachage** :
- H1(clé) = clé AND 0x1FFF (13 bits de poids faible)
- H2(clé) = (clé >> 16) AND 0x1FFF (bits 16 à 28)

**Lookup** : Pour savoir si un coup réversible pourrait créer une répétition, on calcule la différence de clés entre la position actuelle et une position passée, puis on cherche cette différence dans la table coucou. Si elle est trouvée, un coup existe qui ramènerait à la position passée.

## Faire un coup (do_move)

L'ordre exact des opérations :

1. Initialiser la nouvelle clé : `k = ancienne_clé XOR Zobrist::side`
2. Copier la partie copiable de l'ancien état vers le nouveau (memcpy)
3. Chaîner les états : `nouveau.previous = ancien`
4. Incrémenter : gamePly, rule50, pliesFromNull
5. Extraire les informations du coup (source, destination, pièce, pièce capturée)
6. **Si roque** : déplacer roi et tour, mettre à jour clé et nonPawnKey
7. **Si capture** :
   - Si en passant : case de capture = destination - poussée_pion
   - Mettre à jour pawnKey ou nonPawnKey selon le type capturé
   - Mettre à jour materialKey, nonPawnMaterial
   - Remettre rule50 à 0
8. Mettre à jour la clé pour la pièce qui bouge : `k ^= psq[pièce][source] ^ psq[pièce][destination]`
9. Gérer l'en passant : retirer l'ancien de la clé si existait
10. Mettre à jour les droits de roque : `droits &= NOT(masque[source] OR masque[destination])`
11. Déplacer la pièce sur le plateau (bitboards et tableau)
12. **Si pion** :
    - Double poussée : vérifier si l'en passant est légal, mettre à jour clé
    - Promotion : remplacer le pion par la pièce promue, mettre à jour toutes les clés
    - Remettre rule50 à 0
13. **Si non-pion** : mettre à jour nonPawnKey (et minorPieceKey si cavalier/fou)
14. Finaliser la clé : `état.key = k`
15. Prefetch dans la TT et les historiques
16. Calculer `checkersBB` si le coup donne échec
17. Basculer le trait : `sideToMove = NOT sideToMove`
18. Recalculer les informations de clouage et d'échec (`set_check_info`)
19. Détecter les répétitions (parcours arrière des clés)

## Défaire un coup (undo_move)

Beaucoup plus simple :
1. Remettre le trait : `sideToMove = NOT sideToMove`
2. Selon le type de coup :
   - Promotion : retirer la pièce promue, remettre un pion
   - Roque : appeler do_castling en mode inverse
   - Normal/capture : remettre la pièce à la source, restaurer la pièce capturée si applicable
   - En passant : remettre le pion capturé derrière la case d'en passant
3. Remonter dans la pile d'états : `état = état.previous`
4. Décrémenter gamePly

Toutes les clés, droits de roque, etc. sont automatiquement restaurés car ils étaient dans l'état précédent.

## Static Exchange Evaluation (SEE)

Le SEE estime le résultat d'une série d'échanges sur une case. Algorithme :

1. Calculer la valeur de swap initiale = valeur_pièce_capturée - seuil.
2. Si < 0 : l'échange n'atteint pas le seuil → faux.
3. Soustraire la valeur de la pièce qui capture : swap = valeur_capturante - swap.
4. Si <= 0 : même en perdant la capturante, le seuil est atteint → vrai.
5. Calculer l'occupation résiduelle (retirer source et destination).
6. Calculer tous les attaquants de la case de destination.
7. Alterner les camps en boucle :
   - Trouver l'attaquant de moindre valeur du camp actif.
   - Retirer les pièces clouées de la liste des attaquants.
   - Si aucun attaquant : fin.
   - Basculer le résultat (toggle 0/1).
   - Calculer swap = valeur_attaquant - swap.
   - Si swap < résultat : fin précoce (le camp actif ne peut plus rattraper).
   - Retirer l'attaquant de l'occupation et révéler les attaquants X-ray (découvrir les pièces glissantes derrière).
8. Retourner le résultat booléen.

L'ordre de capture est toujours par valeur croissante : pions d'abord, puis cavaliers, fous, tours, dames, roi en dernier. Le roi ne peut capturer que si l'adversaire n'a plus d'attaquant après.
