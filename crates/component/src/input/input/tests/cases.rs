use super::*;

#[test]
fn content_types_map_to_accessibility_roles() {
    let cases = [
        (None, Role::TextInput),
        (Some(InputContentType::Name), Role::TextInput),
        (Some(InputContentType::NamePrefix), Role::TextInput),
        (Some(InputContentType::GivenName), Role::TextInput),
        (Some(InputContentType::MiddleName), Role::TextInput),
        (Some(InputContentType::FamilyName), Role::TextInput),
        (Some(InputContentType::NameSuffix), Role::TextInput),
        (Some(InputContentType::Nickname), Role::TextInput),
        (Some(InputContentType::JobTitle), Role::TextInput),
        (Some(InputContentType::OrganizationName), Role::TextInput),
        (Some(InputContentType::Location), Role::TextInput),
        (Some(InputContentType::FullStreetAddress), Role::TextInput),
        (Some(InputContentType::StreetAddressLine1), Role::TextInput),
        (Some(InputContentType::StreetAddressLine2), Role::TextInput),
        (Some(InputContentType::AddressCity), Role::TextInput),
        (Some(InputContentType::AddressState), Role::TextInput),
        (Some(InputContentType::AddressCityAndState), Role::TextInput),
        (Some(InputContentType::Sublocality), Role::TextInput),
        (Some(InputContentType::CountryName), Role::TextInput),
        (Some(InputContentType::PostalCode), Role::TextInput),
        (
            Some(InputContentType::TelephoneNumber),
            Role::PhoneNumberInput,
        ),
        (Some(InputContentType::EmailAddress), Role::EmailInput),
        (Some(InputContentType::Url), Role::UrlInput),
        (Some(InputContentType::CreditCardNumber), Role::TextInput),
        (Some(InputContentType::CreditCardName), Role::TextInput),
        (Some(InputContentType::CreditCardGivenName), Role::TextInput),
        (
            Some(InputContentType::CreditCardMiddleName),
            Role::TextInput,
        ),
        (
            Some(InputContentType::CreditCardFamilyName),
            Role::TextInput,
        ),
        (
            Some(InputContentType::CreditCardSecurityCode),
            Role::TextInput,
        ),
        (
            Some(InputContentType::CreditCardExpiration),
            Role::TextInput,
        ),
        (
            Some(InputContentType::CreditCardExpirationMonth),
            Role::TextInput,
        ),
        (
            Some(InputContentType::CreditCardExpirationYear),
            Role::TextInput,
        ),
        (Some(InputContentType::CreditCardType), Role::TextInput),
        (Some(InputContentType::Username), Role::TextInput),
        (Some(InputContentType::Password), Role::PasswordInput),
        (Some(InputContentType::NewPassword), Role::PasswordInput),
        (Some(InputContentType::OneTimeCode), Role::TextInput),
        (
            Some(InputContentType::ShipmentTrackingNumber),
            Role::TextInput,
        ),
        (Some(InputContentType::FlightNumber), Role::TextInput),
        (Some(InputContentType::DateTime), Role::DateTimeInput),
        (Some(InputContentType::Birthdate), Role::DateInput),
        (Some(InputContentType::BirthdateDay), Role::TextInput),
        (Some(InputContentType::BirthdateMonth), Role::TextInput),
        (Some(InputContentType::BirthdateYear), Role::TextInput),
        (Some(InputContentType::CellularEid), Role::TextInput),
        (Some(InputContentType::CellularImei), Role::TextInput),
    ];

    for (content_type, role) in cases {
        assert_eq!(
            accessibility_role(false, content_type, RoleOverride::Implicit),
            Some(role)
        );
    }
}

#[test]
fn multiline_inputs_keep_multiline_accessibility_role() {
    assert_eq!(
        accessibility_role(
            true,
            Some(InputContentType::Password),
            RoleOverride::Implicit
        ),
        Some(Role::MultilineTextInput)
    );
}

#[test]
fn explicit_accessibility_role_overrides_defaults() {
    assert_eq!(
        accessibility_role(
            false,
            Some(InputContentType::Password),
            Role::TextInput.into()
        ),
        Some(Role::TextInput)
    );
    assert_eq!(
        accessibility_role(
            true,
            Some(InputContentType::Password),
            Role::TextInput.into()
        ),
        Some(Role::TextInput)
    );
}

#[test]
fn role_option_converts_to_the_matching_override() {
    assert_eq!(
        RoleOverride::from(Some(Role::Button)),
        RoleOverride::Role(Role::Button)
    );
    assert_eq!(RoleOverride::from(None), RoleOverride::Presentational);
}

#[gpui::test]
fn test_on_paste_builder(cx: &mut gpui::TestAppContext) {
    use gpui::{AppContext as _, Render};

    struct Probe;
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div()
        }
    }

    cx.update(crate::init);
    let _ = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| InputState::new(window, cx));

        assert!(Input::new(&state).paste_handler.is_none());
        let input = Input::new(&state).on_paste(|_, _, _| true);
        assert!(input.paste_handler.is_some());
        Probe
    });
}

#[test]
fn password_content_types_keep_accessibility_values_private() {
    assert!(exposes_accessibility_value(None));
    assert!(!exposes_accessibility_value(Some(
        InputContentType::Password
    )));
    assert!(!exposes_accessibility_value(Some(
        InputContentType::NewPassword
    )));
}
