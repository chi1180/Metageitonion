use super::shogi_move::Move;
use super::types::{Color, HAND_ORDER, Piece, PieceKind, Square};

pub const START_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

/// 将棋の局面。ゲーム層の中心となる値オブジェクト。
#[derive(Clone, Debug)]
pub struct Position {
    pub(crate) board: [Option<Piece>; 81],
    pub(crate) hands: [[u8; 7]; 2],
    pub(crate) side_to_move: Color,
    pub(crate) ply: u32,
    pub(crate) history: Vec<u64>,
    pub(crate) checks: Vec<(Color, bool)>,
}

impl PartialEq for Position {
    fn eq(&self, other: &Self) -> bool {
        self.board == other.board
            && self.hands == other.hands
            && self.side_to_move == other.side_to_move
            && self.ply == other.ply
    }
}

impl Eq for Position {}

impl Position {
    pub fn empty() -> Self {
        Self {
            board: [None; 81],
            hands: [[0; 7]; 2],
            side_to_move: Color::Black,
            ply: 1,
            history: Vec::new(),
            checks: Vec::new(),
        }
    }

    /// 平手初期局面。
    pub fn startpos() -> Self {
        let mut pos = Self::from_sfen(START_SFEN).expect("START_SFEN is a valid SFEN");
        pos.history = vec![pos.hash()];
        pos
    }

    pub fn side_to_move(&self) -> Color {
        self.side_to_move
    }

    /// 盤面・持ち駒・手番から局面を構築する（SFEN パースや棋譜読み込み用）。
    pub fn from_parts(
        board: [Option<Piece>; 81],
        hands: [[u8; 7]; 2],
        side_to_move: Color,
        ply: u32,
    ) -> Self {
        let mut pos = Self {
            board,
            hands,
            side_to_move,
            ply,
            history: Vec::new(),
            checks: Vec::new(),
        };
        pos.history = vec![pos.hash()];
        pos
    }

    pub fn ply(&self) -> u32 {
        self.ply
    }

    pub fn board(&self) -> &[Option<Piece>; 81] {
        &self.board
    }

    pub fn piece_at(&self, sq: Square) -> Option<Piece> {
        self.board[sq.index()]
    }

    pub fn hand(&self, color: Color) -> &[u8; 7] {
        &self.hands[color.index()]
    }

    pub fn hand_count(&self, color: Color, kind: PieceKind) -> u8 {
        kind.hand_index()
            .map(|i| self.hands[color.index()][i])
            .unwrap_or(0)
    }

    pub fn king_square(&self, color: Color) -> Option<Square> {
        self.board
            .iter()
            .enumerate()
            .find_map(|(i, cell)| match cell {
                Some(p) if p.color == color && p.kind == PieceKind::King => Square::from_index(i),
                _ => None,
            })
    }

    /// 合法性検証済みの手を適用する（履歴・千日手情報も更新）。
    pub fn apply_unchecked(&self, mv: Move) -> Position {
        let mut next = self.clone();
        next.apply_core(mv);
        let gives_check = super::rules::in_check(&next, next.side_to_move);
        let hash = next.hash();
        next.history.push(hash);
        next.checks.push((self.side_to_move, gives_check));
        next
    }

    /// 盤面・持ち駒・手番だけを更新する内部処理。
    pub(crate) fn apply_core(&mut self, mv: Move) {
        match mv {
            Move::Normal { from, to, promote } => {
                let piece = self.board[from.index()].take();
                if let Some(mut piece) = piece {
                    if let Some(captured) = self.board[to.index()]
                        && let Some(idx) = captured.kind.unpromote().hand_index()
                    {
                        self.hands[self.side_to_move.index()][idx] += 1;
                    }
                    if promote && let Some(promoted) = piece.kind.promote() {
                        piece.kind = promoted;
                    }
                    self.board[to.index()] = Some(piece);
                }
            }
            Move::Drop { kind, to } => {
                if let Some(idx) = kind.hand_index() {
                    let hand = &mut self.hands[self.side_to_move.index()];
                    if hand[idx] > 0 {
                        hand[idx] -= 1;
                    }
                }
                self.board[to.index()] = Some(Piece::new(self.side_to_move, kind));
            }
        }
        self.side_to_move = self.side_to_move.opposite();
        self.ply += 1;
    }

    /// 履歴を更新せずに盤面だけ適用した複製（自玉の王手判定用）。
    pub(crate) fn apply_simulated(&self, mv: Move) -> Position {
        let mut next = self.clone();
        next.apply_core(mv);
        next
    }

    /// 千日手判定用の局面ハッシュ（盤面・持ち駒・手番から算出）。
    pub fn hash(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for byte in self.base_sfen().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }

    /// 現在の局面が出現した回数（履歴込み）。
    pub fn repetition_count(&self) -> usize {
        let current = self.hash();
        self.history.iter().filter(|&&h| h == current).count()
    }

    /// 持ち駒に追加できる駒種の一覧。
    pub fn hand_kinds() -> &'static [PieceKind; 7] {
        &HAND_ORDER
    }
}
