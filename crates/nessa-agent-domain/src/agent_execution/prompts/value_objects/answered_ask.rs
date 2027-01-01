#![deny(missing_docs)]

use crate::agent_execution::ExecutionError;

/// The question of an agent that a person's message answered, as it stood when
/// they answered: what was asked, the options it offered in their order, and
/// the option the message names. A message that answers in other words names
/// none. The message's own text stays the whole answer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AnsweredAsk {
    ask: Box<str>,
    question: Box<str>,
    options: Box<[Box<str>]>,
    picked: Option<u8>,
}
impl AnsweredAsk {
    /// Characters in a question's id: lowercase hexadecimal digits.
    pub const ID_BYTES: usize = 32;
    /// Most UTF-8 bytes of the question.
    pub const MAX_QUESTION_BYTES: usize = 160;
    /// Most UTF-8 bytes of one option.
    pub const MAX_OPTION_BYTES: usize = 40;
    /// Most options one question offers.
    pub const MAX_OPTIONS: usize = 4;

    /// The question `ask` with its `options`, answered by the option at
    /// `picked`, counted from 0, or by none of them. Spaces around the
    /// question and its options are left out.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::InvalidAnsweredAsk`] for an id that is not
    /// [`Self::ID_BYTES`] lowercase hexadecimal digits, a question or an
    /// option that says nothing or passes its bound, no options or more than
    /// [`Self::MAX_OPTIONS`], or a pick that names no option.
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_agent_domain::agent_execution::prompts::AnsweredAsk;
    ///
    /// let id = "0123456789abcdef0123456789abcdef";
    /// let answered = AnsweredAsk::new(id, "Which day?", ["Saturday", "Sunday"], Some(1))?;
    /// assert_eq!(answered.picked(), Some(1));
    /// assert!(AnsweredAsk::new(id, "Which day?", ["Saturday"], Some(1)).is_err());
    /// # Ok::<(), nessa_agent_domain::agent_execution::ExecutionError>(())
    /// ```
    pub fn new<'text>(
        ask: &str,
        question: &str,
        options: impl IntoIterator<Item = &'text str>,
        picked: Option<u8>,
    ) -> Result<Self, ExecutionError> {
        let says = |text: &str, most: usize| {
            let text = text.trim();
            (!text.is_empty() && text.len() <= most).then(|| text.into())
        };
        let named = ask.len() == Self::ID_BYTES
            && ask
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        let question = says(question, Self::MAX_QUESTION_BYTES);
        let options: Option<Box<[Box<str>]>> = options
            .into_iter()
            .take(Self::MAX_OPTIONS + 1)
            .map(|option| says(option, Self::MAX_OPTION_BYTES))
            .collect();
        match (question, options) {
            (Some(question), Some(options))
                if named
                    && (1..=Self::MAX_OPTIONS).contains(&options.len())
                    && picked.is_none_or(|at| usize::from(at) < options.len()) =>
            {
                Ok(Self {
                    ask: ask.into(),
                    question,
                    options,
                    picked,
                })
            }
            _ => Err(ExecutionError::InvalidAnsweredAsk),
        }
    }
    /// The question's id.
    pub fn ask(&self) -> &str {
        &self.ask
    }
    /// What was asked.
    pub fn question(&self) -> &str {
        &self.question
    }
    /// The options, in the order they were offered.
    pub fn options(&self) -> impl ExactSizeIterator<Item = &str> {
        self.options.iter().map(AsRef::as_ref)
    }
    /// Bytes this value holds beside its own size: the id, the question and
    /// every option with its entry in the list.
    pub fn payload_bytes(&self) -> usize {
        let options = self.options.iter().map(|option| option.len());
        std::mem::size_of_val(&*self.options)
            .saturating_add(self.ask.len())
            .saturating_add(self.question.len())
            .saturating_add(options.sum())
    }
    /// The place of the option the message names, counted from 0.
    pub fn picked(&self) -> Option<u8> {
        self.picked
    }
}
