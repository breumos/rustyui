//! Where children stand in a layout.

/// Where children stand across a layout, or lines of text in their box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    /// At the left of a column or the top of a row.
    Start,
    /// In the middle.
    Center,
    /// At the right of a column or the bottom of a row.
    End,
    /// From one side to the other, which is what a layout does without being told.
    Stretch,
    /// On the line of the first line of text of each child, so texts of different sizes read as
    /// one line. Only in a [`row`](crate::row); in a column it is the same as `Start`.
    Baseline,
}

/// Where the children of a layout stand along it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Justify {
    /// Together at the top of a column or the left of a row.
    Start,
    /// Together in the middle.
    Center,
    /// Together at the bottom of a column or the right of a row.
    End,
    /// The first and last at the ends, with the free space shared between the children.
    Between,
    /// Each child with the same free space on both sides, so the space at the ends is half of the
    /// space between the children.
    Around,
    /// The same free space between the children and at both ends.
    Evenly,
}
